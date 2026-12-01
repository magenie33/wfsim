"""Join the flight survey to emitted resources and verify its numerical speed controls."""
import argparse
import csv
import hashlib
import json
import math
from collections import Counter
from pathlib import Path
from zipfile import ZipFile

from audit_client_co import verified_data_archive, write_table


def binding(row):
    return (row['weapon'], row['form'], row['owner'], row['behavior_field'],
            str(row['slot']), row['emitted_resource'])


def run(roster_batch, package_batch, seed, out, beacon_batch=None):
    with verified_data_archive(roster_batch) as archive:
        survey = json.loads(archive.read('projectile-flight-roster-matrix.json'))
    summary = survey['summary']
    if hashlib.sha256(seed.read_bytes()).hexdigest() != summary['seed_csv_sha256']:
        raise ValueError('flight seed index digest mismatch')
    with seed.open(encoding='utf-8-sig', newline='') as stream:
        seed_rows = list(csv.DictReader(stream))
    if Counter(binding(r)[:-1] for r in seed_rows) != Counter(binding(r)[:-1] for r in survey['seed_index_enriched']):
        raise ValueError('flight survey omits or changes a seed binding')
    payload = package_batch / 'evidence.zip'
    manifest = json.loads((package_batch / 'manifest.json').read_bytes())
    if hashlib.sha256(payload.read_bytes()).hexdigest() != next(
            f['sha256'] for f in manifest['files'] if f['path'] == payload.name):
        raise ValueError('projectile catalog digest mismatch')
    with ZipFile(payload) as archive:
        guns = json.loads(archive.read('track2_gun_projectiles/gun-projectile-full-calibration-roster.json'))
    forms = {r['profile_id']: r for r in guns['forms']}
    reported = {binding(r)[:-1]: r['emitted_resource'] for r in survey['seed_index_enriched']}
    stages = []
    family_resources = {}
    for row in seed_rows:
        form = forms[row['profile']]
        branch = form['branch_key']
        key = (form['weapon_id'], form['form_id'], form['native_owner'], branch['behavior_source_field'],
               str(branch['dispatch_behavior_index']), form['w3d_projectile_path'] or '')
        if key != binding(row):
            raise ValueError(f'projectile binding mismatch: {key}')
        selected = reported[key[:-1]]
        if selected and selected not in form['reachable_entity_chain']:
            raise ValueError(f'survey emission outside the reachable resources: {selected}')
        for path in form['reachable_entity_chain']:
            projectile = guns['projectile_catalog'][path]
            physics = projectile['flight_physics'] or {}
            fuse = projectile['penetration_bounce_and_fuse'] or {}
            family_resources.setdefault(row['weapon'], set()).add(path)
            slots = form['projectile_slots']['resolved']
            stages.append(dict(weapon=row['weapon'], form=row['form'], owner=row['owner'],
                               field=row['behavior_field'], slot=row['slot'], phase=row['phase'],
                               resource=path, resource_selectors='|'.join(k for k, v in slots.items() if v == path),
                               primary_resource=path == row['emitted_resource'], survey_emission=path == selected,
                               launch_mps=physics.get('Speed_effective'), min_mps=physics.get('MinSpeed_declared'),
                               max_mps=physics.get('MaxSpeed_effective'), acceleration=physics.get('KinematicAccel'),
                               gravity_enabled=physics.get('GravityEnabled'), lifetime_s=physics.get('MaxLife'),
                               expiry_flag=fuse.get('ExplodeOnLifeExpired')))
    controls = []
    for family in survey['candidate_family_controls']:
        name = family['candidate']
        # Family labels select rows for review. Only an exact resource match validates a sample.
        related = set().union(*(resources for weapon, resources in family_resources.items()
                                if f'_{name}_' in f'_{weapon}_'))
        representative = family.get('representative_projectile')
        for c in family.get('speed_mod_controls', []):
            physics = family['base_physics']
            v0, vmax = physics['speed'], physics['max_speed']
            if not (math.isclose(c['v_init'], max(0.1 * v0, v0 * c['mult']), abs_tol=1e-4)
                    and math.isclose(c['v_max'], max(vmax, vmax * c['mult']), abs_tol=1e-4)):
                raise ValueError(f'inconsistent upgrade arithmetic: {name}')
        controls.append(dict(candidate=name, supplied_representative=representative,
                             representative_verified_for_gun_family=representative in related,
                             numeric_upgrade_controls=len(family.get('speed_mod_controls', [])),
                             gun_family_resources='|'.join(sorted(related)), status=family.get('status', 'sampled')))
    out.mkdir(parents=True, exist_ok=True)
    write_table(out / 'projectile-stages.csv', stages)
    write_table(out / 'family-controls.csv', controls)
    write_table(out / 'reverse-join-candidates.csv', survey['reverse_join_absent_from_gun_seed'])
    if beacon_batch:
        with verified_data_archive(beacon_batch) as archive:
            rocket = json.loads(archive.read('envoy-reticle-beacon-controls.json'))
        trajectories = []
        for name, result in rocket['scenarios'].items():
            for sample in result['samples']:
                x, y, z = sample['pos_xyz']
                trajectories.append(dict(scenario=name, tick=sample['tick'], time_s=sample['t_s'],
                                         ads=sample['ads_active'], x=x, y=y, z=z,
                                         speed_mps=sample['speed_m_s'], terminal=result['event'],
                                         terminal_time_s=result['t_s'], exploded=result['exploded']))
        write_table(out / 'envoy-flight-controls.csv', trajectories)
    print(f'{len(seed_rows)} bindings, {len(stages)} reachable stage rows, {len(controls)} candidate families')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ('roster_batch', 'package_batch', 'seed', 'out'):
        parser.add_argument(arg, type=Path)
    parser.add_argument('--beacon-batch', type=Path, help='reticle-beacon sample and terminal controls')
    run(**vars(parser.parse_args()))
