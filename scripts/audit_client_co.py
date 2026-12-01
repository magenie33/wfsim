"""Compare WFSim with a client projectile calibration batch. Write review tables to OUT.

Usage: python scripts/audit_client_co.py BATCH OUT
BATCH contains manifest.json and evidence.zip from PROJ-HITSCAN-01.
"""
import argparse
import csv
import hashlib
import io
import json
import math
from collections import Counter
from pathlib import Path
from zipfile import ZipFile

import yaml

ROOT = Path(__file__).resolve().parents[1]


def write_table(path, rows):
    with path.open('w', encoding='utf-8-sig', newline='') as stream:
        writer = csv.DictWriter(stream, fieldnames=list(rows[0]))
        writer.writeheader()
        writer.writerows(rows)


def projectile_stages(roster):
    rows = []
    for form in roster['forms']:
        slots = form['projectile_slots']['resolved']
        for path in form['reachable_entity_chain']:
            obj = roster['projectile_catalog'][path]
            impact = obj.get('direct_impact_and_falloff') or {}
            radial = obj.get('radial_explosion') or {}
            cluster = obj.get('cluster_submunitions') or {}
            for stage, attack in [('contact', impact.get('AttackData')),
                                  ('explosion', radial.get('ExplosiveAttack'))]:
                if not attack:
                    continue
                rows.append(dict(weapon=form['weapon_id'], form=form['form_id'],
                                 profile=form['profile_id'], owner=form['native_owner'],
                                 projectile=path, slot='|'.join(k for k, v in slots.items() if v == path),
                                 stage=stage, declared_amount=attack.get('Amount'),
                                 through_impact_behavior=impact.get('DealDamageThroughImpactBehavior') if stage == 'contact' else None,
                                 child=cluster.get('ClusterProjectiles'),
                                 child_count=cluster.get('NumClusterProjectiles_effective_capped_20'),
                                 co_class='unresolved'))
    return rows


def check_throw_controls(proof, base):
    samples = proof['direct_throw_unicorn_sweeps_glaive_prime_turbo']
    if not {0, 1}.issubset(s['active_unique_procs'] for s in samples):
        raise ValueError('missing zero or one type control')
    for sample in samples:
        n = sample['active_unique_procs']
        expected = base * (1 + sample['primed_pressure_point_bonus'] + n * sample['co_per_proc_f32'])
        for mode in (0, 1):
            result = sample[f'direct_throw_damage_mode{mode}_f32']
            if not math.isclose(result, expected, rel_tol=1e-6):
                raise ValueError(f'Glaive Prime throw: {n} types, mode {mode}, {result} != {expected}')
    gates = {r['case']: r['co_eval_158f4b0_called'] for r in proof['damage_controller_radial_gate_unicorn']}
    if gates['standard_lotus_melee_glaive_heavy_recall_aoe'] or not gates['powersuit_owned_non_melee_weapon_packet']:
        raise ValueError('unexpected radial gate control')


def cluster_comparison(wid, attack, form, catalog):
    rows = []
    slots = form['projectile_slots']['resolved']
    if 'MultiShotProjectileType' not in slots or 'projectileType' not in slots:
        return rows
    ordinary = attack.get('cluster') or {}
    additional = (attack.get('additional_projectile') or {}).get('cluster') or ordinary
    for slot, cluster in [('projectileType', ordinary), ('MultiShotProjectileType', additional)]:
        parent = catalog.get(slots[slot]) or {}
        resource = parent.get('cluster_submunitions') or {}
        if not resource.get('ClusterProjectiles'):
            continue
        child = catalog[resource['ClusterProjectiles']]
        radial = cluster.get('radial_damage', cluster.get('radial', {}).get('damage'))
        values = [
            ('count', cluster.get('count'), resource['NumClusterProjectiles_effective_capped_20']),
            ('contact', sum(cluster['damage'].values()) if 'damage' in cluster else None,
             child['direct_impact_and_falloff']['AttackData']['Amount']),
            ('explosion', sum(radial.values()) if radial is not None else None,
             child['radial_explosion']['ExplosiveAttack']['Amount']),
        ]
        for part, configured, client in values:
            rows.append(dict(entry=wid, slot=slot, parent=slots[slot], child=child['path'],
                             part=part, configured=configured, client=client,
                             comparison='unresolved' if None in (client, configured) else
                             'match' if configured == client else 'disagreement'))
    return rows


def compare_roster(glaives, guns):
    weapons = {}
    for path in sorted((ROOT / 'data/weapons').glob('*/*.yaml')):
        with path.open(encoding='utf-8') as stream:
            spec = yaml.safe_load(stream)
        weapons[spec['id']] = spec
    by_owner = {g['weapon_path']: g for g in glaives if g['impact_behavior_type'].endswith('/MeleeImpactBehavior')}
    forms = {(f['native_owner'], f['weapon_id'], f['form_id']): f for f in guns['forms']
             if 'MultiShotProjectileType' in f['projectile_slots']['resolved']}
    rows = []
    cluster_rows = []
    for wid, spec in weapons.items():
        parent = spec
        while not parent.get('internal_name') and parent.get('inherits'):
            parent = weapons[parent['inherits']]
        native_path = parent.get('internal_name')
        form = spec.get('form')
        glaive = by_owner.get(native_path)
        attack = spec.get('attack', {})
        parts = {'entry': spec.get('co_behavior')}
        native_form = forms.get((native_path, spec.get('transform_group') or parent['id'], form))
        if native_form:
            cluster_rows.extend(cluster_comparison(wid, attack, native_form, guns['projectile_catalog']))
        evidence = {}
        if glaive and form in ('throw', 'charged_throw'):
            slot = 'uncharged_projectile' if form == 'throw' else 'charged_turbo_projectile'
            proj = glaive.get(slot)
            if proj and '/Lotus/Types/Weapon/Glaive' in proj['ancestry_leaf_first']:
                fields = proj['parsed_fields']
                if fields.get('DealDamageThroughImpactBehavior') == 1:
                    evidence['entry'] = ('additive_with_base_damage', proj['path'])
                if (fields.get('ExplosiveAttack', {}).get('Amount', 0) > 0
                        and attack.get('radial', {}).get('blast_kind') == 'in_flight'):
                    evidence['recall_radial'] = ('inert', proj['path'])
                    parts['recall_radial'] = spec.get('co_behavior') if attack['radial'].get('takes_condition_overload') else 'inert'
        for part, model in parts.items():
            native, path = evidence.get(part, ('unresolved', None))
            comparison = 'unresolved' if not path else 'match' if native == model else 'disagreement'
            rows.append(dict(entry=wid, form=form, part=part, owner=native_path, projectile=path,
                             configured_class=model, client_class=native, comparison=comparison))
    return rows, cluster_rows


def verified_data_archive(batch):
    manifest = (batch / 'manifest.json').read_bytes()
    ready = json.loads((batch / 'READY.json').read_bytes())
    if hashlib.sha256(manifest).hexdigest() != ready['manifest_sha256']:
        raise ValueError(f'{batch}: manifest digest mismatch')
    payload = (batch / 'data.zip').read_bytes()
    expected = next(f['sha256'] for f in json.loads(manifest)['files'] if f['path'] == 'data.zip')
    if hashlib.sha256(payload).hexdigest() != expected:
        raise ValueError(f'{batch}: data digest mismatch')
    return ZipFile(io.BytesIO(payload))


def direct_route_controls(batch):
    with verified_data_archive(batch) as archive:
        matrix = json.loads(archive.read('co-applicability.json'))
        controls = {name: json.loads(archive.read(name))['controls'] for name in
                    ('beam-getter-cross.json', 'projectile-getter-cross.json')}
    rows = []
    for slot in matrix['slots']:
        identity = {k: slot[k] for k in ('owner', 'field', 'slot')}
        paths = slot['controlled_direct_paths']
        for path in paths:
            sample = controls[path['file']][path['row']]
            if any(sample[k] != v for k, v in identity.items()):
                raise ValueError(f'control belongs to a different slot: {identity}')
            quad = {}
            for control in sample['quad']:
                modded = control.get('ordinary', control.get('point_blank'))
                primed = control.get('primed', control.get('target_primed'))
                packet = control.get('P', control.get('input'))
                reference = control.get('R', control.get('reference'))
                expected = packet + (reference * 0.7999992370605469 if primed else 0.0)
                if not math.isclose(control['output'], expected, abs_tol=1e-4, rel_tol=2e-6):
                    raise ValueError(f'CO evaluator mismatch: {identity}')
                quad[modded, primed] = control['output']
            rows.append(dict(**identity, route=path['route'], resource=path.get('resource'),
                             reference_resource=sample.get('reference_resource'),
                             additional_selector=path['extra_selector_active'], route_class=path['co_class'],
                             plain=quad[False, False], primed=quad[False, True],
                             modded=quad[True, False], modded_primed=quad[True, True]))
        if not paths:
            rows.append(dict(**identity, route_class='unresolved'))
    return rows


def player_stage_controls(batch, readback=None):
    with verified_data_archive(batch) as archive:
        crosswalk = json.loads(archive.read('co-player-stage-gaps-crosswalk.json'))
        summary = json.loads(archive.read('co-player-stage-gaps-summary.json'))
    rows = []
    cases = 0
    bindings = set()
    for binding in crosswalk['bindings']:
        key = (binding['owner'], binding['behavior_field'], binding['slot'])
        if key in bindings:
            raise ValueError(f'duplicate player binding: {key}')
        bindings.add(key)
        for stage in binding['stages'] or [{}]:
            entry = dict(owner=key[0], behavior_field=key[1], slot=key[2],
                         candidate_forms='|'.join(binding['candidate_wfsim_forms']),
                         stage=stage.get('stage'), selector=stage.get('selector'),
                         co_class=stage.get('co_class', binding['classification']),
                         reason=stage.get('missing_dependency') or binding.get('exclusion_reason'))
            quads = [(name, quad) for name, quad in stage.items() if name.startswith('quad')]
            for name, quad in quads or [('', [])]:
                outputs = {}
                for c in quad:
                    expected = c['pre_co'] + c['reference'] * 0.7999992370605469 * c['target_primed']
                    if not math.isclose(c['post_co'], expected, rel_tol=2e-6, abs_tol=1e-4):
                        raise ValueError(f'player stage CO mismatch: {entry}')
                    outputs[c['ordinary_mod'], c['target_primed']] = c['post_co']
                if name and (len(quad) != 4 or len(outputs) != 4):
                    raise ValueError(f'incomplete player stage controls: {entry}')
                cases += len(quad)
                rows.append(dict(**entry, source_condition=name, bare=outputs.get((False, False)),
                                 primed=outputs.get((False, True)), modded=outputs.get((True, False)),
                                 modded_primed=outputs.get((True, True))))
    if cases != summary['total_native_numeric_cases'] or len(bindings) != summary['total_bindings_audited']:
        raise ValueError('player stage coverage differs from its summary')
    if readback is not None:
        with verified_data_archive(readback) as archive:
            fixes = json.loads(archive.read('r48-readback-fixes.json'))
        resolved = fixes['tatsu_resolution']
        carrier = resolved['carrier_path']
        keys = {(r['owner'], r['behavior_field'], r['slot']) for r in crosswalk['bindings']
                for stage in r['stages'] if stage.get('projectile_path') == carrier.rsplit('/', 1)[1]
                and r['owner'].rsplit('/', 1)[0] == carrier.rsplit('/', 1)[0]}
        matches = [r for r in rows if (r['owner'], r['behavior_field'], r['slot']) in keys
                   and r['stage'] == 'primary_projectile_unindexed']
        if len(matches) != 1:
            raise ValueError('readback carrier does not resolve exactly one original stage')
        emitter = matches[0]
        emitter.update(stage='cluster_carrier', selector=carrier, co_class='non_damaging_emitter',
                       reason=resolved['runtime_dependency'])
        for route in ('additive', 'folded'):
            quad = resolved[f'seeker_direct_co_{route}_quad']
            values = {(c['ordinary_mod'], c['target_primed']): c['post_co'] for c in quad}
            for c in quad:
                expected = c['pre_co'] + c['reference'] * 0.7999992370605469 * c['target_primed']
                if not math.isclose(c['post_co'], expected, rel_tol=2e-6, abs_tol=1e-4):
                    raise ValueError(f'invalid seeker control: {route}')
            rows.append(dict(emitter, stage='seeker_contact', selector=resolved['seeker_path'],
                             co_class='conditional_reference', source_condition=route,
                             reason='Numerical control with the indicated reference selection',
                             bare=values[False, False], primed=values[False, True],
                             modded=values[True, False], modded_primed=values[True, True]))
    return rows


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('batch', type=Path)
    cli.add_argument('out', type=Path)
    cli.add_argument('--direct-batch', type=Path, help='verified direct reference roster batch')
    cli.add_argument('--stage-batch', type=Path, help='verified player-stage crosswalk batch')
    cli.add_argument('--readback-batch', type=Path, help='verified stage crosswalk corrections')
    args = cli.parse_args()
    if args.readback_batch and not args.stage_batch:
        cli.error('--readback-batch requires --stage-batch')
    manifest = json.loads((args.batch / 'manifest.json').read_text(encoding='utf-8'))
    payload = (args.batch / 'evidence.zip').read_bytes()
    expected = next(f['sha256'] for f in manifest['files'] if f['path'] == 'evidence.zip')
    if hashlib.sha256(payload).hexdigest() != expected:
        raise ValueError('evidence.zip digest mismatch')
    with ZipFile(io.BytesIO(payload)) as archive:
        def read(name):
            return json.loads(archive.read(name))
        guns = read('track2_gun_projectiles/gun-projectile-full-calibration-roster.json')
        melee = read('track3_melee_ranged/melee-ranged-full-calibration-roster.json')
        controls = read('track3_melee_ranged/melee-ranged-unicorn-controls.json')
    glaives = melee['glaives_calibration_table']
    proof = controls['suite2_glaive_turbo_heavy_recall_and_condition_overload']['condition_overload_direct_vs_radial_proof']
    prime = next(g for g in glaives if g['weapon_path'].endswith('/PrimeGlaiveWeapon'))
    check_throw_controls(proof, prime['charged_turbo_projectile']['parsed_fields']['AttackData']['Amount'])
    roster, clusters = compare_roster(glaives, guns)
    stages = projectile_stages(guns)
    args.out.mkdir(parents=True, exist_ok=True)
    write_table(args.out / 'co-roster.csv', roster)
    write_table(args.out / 'co-projectile-stages.csv', stages)
    if args.direct_batch:
        direct = direct_route_controls(args.direct_batch)
        # Unresolved slots have only identity and status; serialize the union of columns.
        columns = dict.fromkeys(k for row in direct for k in row)
        write_table(args.out / 'co-direct-native.csv', [columns | row for row in direct])
        print('direct route controls:', dict(Counter(row['route_class'] for row in direct)))
    if args.stage_batch:
        write_table(args.out / 'co-player-stages.csv', player_stage_controls(args.stage_batch, args.readback_batch))
    if clusters:
        write_table(args.out / 'co-cluster-inputs.csv', clusters)
    print(manifest['client_build'], expected)
    print(len({r['entry'] for r in roster}), 'entries;', dict(Counter(r['comparison'] for r in roster)))
    print('cluster inputs:', dict(Counter(r['comparison'] for r in clusters)))
    print(len(guns['forms']), 'firearm projectile profiles;', len(stages), 'declared stage rows')
    return int(any(r['comparison'] == 'disagreement' for r in roster + clusters))


if __name__ == '__main__':
    raise SystemExit(main())
