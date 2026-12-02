"""Inventory explicit runtime gaps in normalized catalogs. Requires PyYAML."""
import argparse
import csv
import hashlib
import json
import re
import subprocess
from collections import Counter
from pathlib import Path
from zipfile import ZipFile

import yaml

ROOT = Path(__file__).resolve().parents[1]
MARKER = re.compile(r'unmodel(?:l)?ed(?:_.*)?$')
CLAUSES = {'unmodeled', 'unmodelled', 'unmodelled_weapons', 'passive_unmodelled', 'lower_ranks_unmodelled'}
REFERENCE = {'i18n', 'notes.yaml', 'unmodelled', 'surveys'}
COLUMNS = ('area', 'file', 'pointer', 'owner', 'resource', 'declaration', 'mechanism', 'clause', 'context')


def child(pointer, key):
    return pointer + '/' + str(key).replace('~', '~0').replace('/', '~1')


def walk(node, pointer, owner, resource, description, reasons):
    if isinstance(node, list):
        for index, item in enumerate(node):
            yield from walk(item, child(pointer, index), owner, resource, description, reasons)
        return
    if not isinstance(node, dict):
        return
    owner = node.get('id', owner)
    resource = node.get('internal_name', resource)
    description = node.get('description', description)
    kind = node.get('kind')
    if isinstance(kind, str) and MARKER.fullmatch(kind):
        text = node.get('text') or node.get('clause') or description or kind
        yield (child(pointer, 'kind'), owner, resource, 'effect', kind, text, node)
    for key, value in node.items():
        path = child(pointer, key)
        if key not in CLAUSES:
            yield from walk(value, path, owner, resource, description, reasons)
            continue
        if not value:
            continue
        for index, item in enumerate(value if isinstance(value, list) else [value]):
            mechanism = key
            if isinstance(item, dict) and 'reason' in item:
                mechanism = item['reason']
                text = reasons[mechanism]['text']
                for k, v in item.items():
                    text = text.replace('{' + k + '}', str(v))
            elif key == 'passive_unmodelled':
                text = node.get('passive_remainder') or node['passive']
            elif key == 'lower_ranks_unmodelled':
                text = description or str(owner)
            else:
                text = item if isinstance(item, str) else json.dumps(item, ensure_ascii=False, sort_keys=True)
            yield (child(path, index) if isinstance(value, list) else path,
                   owner, resource, key, mechanism, text, item)


def inventory(root):
    data = root / 'data'
    reasons = yaml.safe_load((data / 'unmodelled/reasons.yaml').read_text())['reasons']
    rows = []
    for path in sorted(data.rglob('*.yaml')):
        area = path.relative_to(data).parts[0]
        if area in REFERENCE:
            continue
        source = path.read_text(encoding='utf8')
        if 'unmodel' not in source:
            continue
        for pointer, owner, resource, decl, mech, clause, context in walk(
                yaml.safe_load(source), '', path.stem, '', '', reasons):
            rows.append(dict(zip(COLUMNS, (area, path.relative_to(root).as_posix(), pointer, owner, resource,
                                           decl, mech, clause, json.dumps(context, ensure_ascii=False, sort_keys=True)))))
    return rows


def add_loader_gaps(root, rows, loader):
    declared = {(r['area'], r['owner'], r['mechanism']) for r in rows if r['declaration'] == 'effect'}
    paths = {(area, p.stem): p for area in ('mods', 'arcanes', 'evolutions', 'warframe_abilities')
             for p in (root / 'data' / area).rglob('*.yaml')}
    consumed = set()
    for finding in loader:
        area, owner, reason = (finding[k] for k in ('area', 'id', 'reason'))
        if (area, owner, reason) in declared:
            continue
        path = paths[area, owner]
        source = yaml.safe_load(path.read_text(encoding='utf8'))
        if area == 'warframe_abilities':
            rows.append(dict(area=area, owner=owner, resource=source.get('internal_name', ''),
                             file=path.relative_to(root).as_posix(), pointer='/stats',
                             declaration=finding.get('kind', 'missing_ability_stats'), mechanism='ability_stat_card', clause=reason,
                             context=json.dumps(source.get('description', ''), ensure_ascii=False)))
            continue
        for i, effect in enumerate(source['effects']):
            kind = effect.get('kind', '')
            if kind.replace('_', ' ') != reason.replace('_', ' ') or (path, i) in consumed:
                continue
            rows.append(dict(area=area, owner=owner, resource=source.get('internal_name', ''),
                             file=path.relative_to(root).as_posix(), pointer=f'/effects/{i}/kind',
                             declaration='loader_inert', mechanism=kind, clause=reason,
                             context=json.dumps(effect, ensure_ascii=False, sort_keys=True)))
            consumed.add((path, i))
            break
        else:
            # A recognized outer kind can still reject an unsupported grant.
            rows.append(dict(area=area, owner=owner, resource=source.get('internal_name', ''),
                             file=path.relative_to(root).as_posix(), pointer='/effects',
                             declaration='loader_inert', mechanism=reason, clause=reason,
                             context=json.dumps(source['effects'], ensure_ascii=False, sort_keys=True)))


def local_owners(root):
    owners = {}
    # Transform forms can inherit their group's resource. Ability buff rows can
    # reference the same ability id as the Warframe catalog.
    for directory in ('weapons', 'warframe_abilities', 'warframe_arcanes', 'companion_mods'):
        for path in (root / 'data' / directory).rglob('*.yaml'):
            row = yaml.safe_load(path.read_text(encoding='utf8'))
            if isinstance(row, dict) and row.get('internal_name'):
                owners[directory, row['id']] = row['internal_name']
    return owners


def source_evidence(root, rows, batch):
    manifest = (batch / 'manifest.json').read_bytes()
    digest = lambda data: hashlib.sha256(data).hexdigest()
    if digest(manifest) != json.loads((batch / 'READY.json').read_bytes())['manifest_sha256']:
        raise ValueError('invalid client metadata manifest')
    declared = next(f for f in json.loads(manifest)['files'] if f['path'] == 'data.zip')
    payload = batch / 'data.zip'
    with payload.open('rb') as stream:
        checksum = hashlib.file_digest(stream, 'sha256').hexdigest()
    if checksum != declared['sha256']:
        raise ValueError('invalid client metadata archive')
    owners = local_owners(root)
    assignments = yaml.safe_load((root / "data/surveys/client_gap_owners.yaml").read_text())
    files = {}
    queries = {}
    for row in rows:
        path = row['file']
        if path not in files:
            files[path] = yaml.safe_load((root / path).read_text(encoding='utf8'))
        entry = files[path]
        row['binding'] = 'declared' if row['resource'] else 'unbound'
        assigned = assignments.get(path, {}).get(row['owner'])
        if isinstance(assigned, dict):
            assigned = assigned.get(row['clause'])
        if assigned and not row['resource']:
            row['resource'] = assigned
            row['binding'] = 'verified_package_assignment'
        if not row['resource'] and row['area'] == 'weapons':
            row['resource'] = owners.get(('weapons', entry.get('transform_group')), '')
            if row['resource']:
                row['binding'] = 'transform_group'
        if not row['resource'] and row['area'] == 'abilities':
            candidates = {owners[area, row['owner']] for area in ('warframe_abilities', 'warframe_arcanes', 'companion_mods')
                          if (area, row['owner']) in owners}
            if len(candidates) == 1:
                row['resource'] = candidates.pop()
                row['binding'] = 'ability_source_catalog_id'
        if row['area'] == 'evolutions':
            weapon_resource = owners.get(('weapons', entry.get('weapon')))
            if weapon_resource:
                queries.setdefault((weapon_resource, entry['name']), set()).add(path)
    wanted = {r['resource'] for r in rows if r['resource']}
    records, evo_candidates = {}, {}
    weapon_paths = {resource for resource, _ in queries}
    equipped_evolutions = {}
    with ZipFile(payload) as z:
        english = json.loads(z.read('dict.en.json'))
        parents = {}
        for line in z.open('packages_records.jsonl'):
            record = json.loads(line)
            parents[record['path']] = record.get('parent')
        by_compatibility = {}
        for (weapon_resource, name), filenames in queries.items():
            seen = set()
            while weapon_resource and weapon_resource not in seen:
                depth = len(seen)
                seen.add(weapon_resource)
                by_compatibility.setdefault((weapon_resource, name), []).extend((f, depth) for f in filenames)
                weapon_resource = parents.get(weapon_resource)
        for line in z.open('packages_effective.jsonl'):
            entry = json.loads(line)
            fields = entry['fields']
            path = entry['path']
            if path in weapon_paths:
                references = re.findall(r'^Upgrades=\{\n([^{}]+?)\n\}', fields.get('Evolutions', ''), re.M)
                slots = set()
                for group in references:
                    for ref in group.splitlines():
                        ancestor = path
                        while ancestor:
                            target = ref if ref.startswith('/') else ancestor.rpartition('/')[0] + '/' + ref
                            if target in parents:
                                slots.add(target)
                                break
                            ancestor = parents.get(ancestor)
                equipped_evolutions[path] = slots
            if path not in wanted:
                compat = fields.get('ItemCompatibility', '').removeprefix('ItemCompatibility=')
                tag = fields.get('LocalizeTag', '').removeprefix('LocalizeTag=')
                matches = by_compatibility.get((compat, english.get(tag)))
                if not matches:
                    continue
                for filename, depth in matches:
                    evo_candidates.setdefault(filename, {}).setdefault(depth, set()).add(path)
            # Retain the original field strings so inheritance, selectors and
            # conditional handlers can be examined before any runtime change.
            fields = {k: v for k, v in fields.items() if k in {
                'LocalizeTag', 'ItemCompatibility', 'Upgrades', 'LevelUpgrades',
                'DefaultUpgrades', 'ApplyUpgradesByDefault', 'ConditionalUpgrades',
                'SubUpgrades', 'Script', 'ConditionTag', 'ExtraUpgrades',
                'UpgradeDuration', 'StackMode', 'MaxConditionalStacks',
                'FusionPowerCurve', 'FusionPowerStep', 'MaxFusionLimit',
                'Behaviors', 'WeaponScripts', 'PowerScript', 'PassiveAbilityLocTag',
                'OnHitScript', 'OnProjectileStartScript', 'OnProjectileDeathScript',
                'AttackData', 'ExplosiveAttack', 'EmbedAttack'}}
            records[path] = dict(resource=path, parent=entry.get('parent'), fields=fields)
    for row in rows:
        depths = evo_candidates.get(row['file'], {})
        candidates = depths[min(depths)] if depths else set()
        if not row['resource'] and depths:
            weapon = files[row['file']].get('weapon')
            assigned = equipped_evolutions.get(owners.get(('weapons', weapon)), set())
            selected = assigned.intersection(set.union(*depths.values()))
            if len(selected) == 1:
                row['resource'] = selected.pop()
                row['binding'] = 'weapon_evolutions_and_localization'
        if not row['resource'] and len(candidates) == 1:
            row['resource'] = next(iter(candidates))
            row['binding'] = ('ancestor_compatibility_and_localization' if min(depths) else 'exact_compatibility_and_localization')
        row['source_record'] = 'available' if row['resource'] in records else 'unbound'
    return records


def lane(row):
    return {
        'weapons': 'weapon attacks and form dispatch', 'arcanes': 'weapon arcane callbacks',
        'evolutions': 'Incarnon conditions and upgrades', 'mods': 'weapon mods and ranks',
        'abilities': 'ability-to-weapon buffs', 'enemies': 'enemy state and reactions',
        'warframe_mods': 'Warframe mod effects', 'warframe_arcanes': 'Warframe arcane callbacks',
        'warframes': 'Warframe passives', 'warframe_abilities': 'Warframe abilities',
        'mod_sets': 'set bonuses', 'rivens': 'riven stat consumers',
    }.get(row['area'], 'companion equipment and actions')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--root', type=Path, default=ROOT)
    parser.add_argument('--csv', type=Path)
    parser.add_argument('--client-batch', type=Path, help='verified offline metadata batch')
    parser.add_argument('--evidence', type=Path, help='export matched source records as JSONL')
    parser.add_argument('--loader-json', type=Path, help='saved catalog_gap_effects output for the selected checkout')
    args = parser.parse_args()
    if args.evidence and not args.client_batch:
        parser.error('--evidence needs --client-batch')
    rows = inventory(args.root)
    loader = (json.loads(args.loader_json.read_text()) if args.loader_json else
              json.loads(subprocess.check_output(['cargo', 'run', '-q', '-p', 'wfsim-engine',
                                                   '--bin', 'catalog_gap_effects'], cwd=args.root)))
    add_loader_gaps(args.root, rows, loader)
    for row in rows:
        row['workstream'] = lane(row)
    if args.client_batch:
        records = source_evidence(args.root, rows, args.client_batch)
        if args.evidence:
            with args.evidence.open('w', encoding='utf8') as stream:
                for key in sorted(records):
                    stream.write(json.dumps(records[key], ensure_ascii=False, sort_keys=True) + '\n')
    if args.csv:
        with args.csv.open('w', encoding='utf-8-sig', newline='') as f:
            writer = csv.DictWriter(f, fieldnames=(*COLUMNS, 'workstream', *(('binding', 'source_record') if args.client_batch else ())))
            writer.writeheader()
            writer.writerows(rows)
    counts = Counter(row['area'] for row in rows)
    for area, count in sorted(counts.items()):
        print(f'{area}: {count}')
    print(f'{len(rows)} declarations in {len({row["file"] for row in rows})} files')


if __name__ == '__main__':
    main()
