#!/usr/bin/env python3
"""Measure local statistics headroom and retire superseded derived state in short transactions."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import time


def query(sql, **variables):
    args = ['psql', '-XAtq', '-v', 'ON_ERROR_STOP=1', '-d', os.environ.get('PGDATABASE', 'wfsim')]
    for key, value in variables.items():
        args.extend(['-v', f'{key}={value}'])
    result = subprocess.run(args, input="SET search_path=public,pg_catalog; SET statement_timeout='4s'; "
                            "SET lock_timeout='250ms';\n" + sql, text=True, capture_output=True, timeout=8)
    if result.returncode:
        raise RuntimeError(result.stderr.strip())
    return result.stdout.strip()


def available(path):
    fs = os.statvfs(path)
    return fs.f_bavail * fs.f_frsize


def disk_budget(journal, margins, cushion):
    room = min(margins)
    return (0 if room <= 0 else journal + room // 2, room // 2 > 2 * cushion)


PATHS = """
WITH stat_tables AS MATERIALIZED(SELECT oid FROM pg_class WHERE relnamespace='public'::regnamespace
 AND relkind='r' AND starts_with(relname,'state_statistics_'))
SELECT json_build_object('local',inet_server_addr() IS NULL,'root',current_setting('data_directory'),'bytes',pg_total_relation_size('state_statistics_journal'),
 'allocated',(SELECT sum(pg_total_relation_size(c.oid)) FROM stat_tables c),
 'paths',(SELECT json_agg(DISTINCT pg_relation_filepath(c.oid)) FROM pg_class c
 WHERE c.oid IN(SELECT oid FROM stat_tables UNION ALL SELECT indexrelid FROM pg_index WHERE indrelid IN(SELECT oid FROM stat_tables))));
"""


def sample(root_floor, data_floor, cushion):
    location = json.loads(query(PATHS))
    if not location['local']:
        raise RuntimeError('statistics maintenance requires a local PostgreSQL socket')
    root = Path(location['root']).resolve(strict=True)
    wal = (root / 'pg_wal').resolve(strict=True)
    margins = [available(root) - root_floor, available(wal) - root_floor]
    for path in location['paths']:
        directory = (root / path).parent.resolve(strict=True)
        margins.append(available(directory) - data_floor)
    ceiling, baseline = disk_budget(location['bytes'], margins, cushion)
    query("""INSERT INTO state_statistics_disk_sample VALUES(1,clock_timestamp()+interval '3 minutes',
      :'ceiling'::bigint,:'stale'::bigint,:'projection'::bigint,:'baseline'::boolean) ON CONFLICT(id) DO UPDATE SET
      valid_until=excluded.valid_until,journal_ceiling=excluded.journal_ceiling,stale_ceiling=excluded.stale_ceiling,projection_ceiling=excluded.projection_ceiling,baseline_allowed=excluded.baseline_allowed;""",
          ceiling=ceiling, stale=min(ceiling, location['bytes'] + cushion),
          projection=location['allocated'] + max(0, min(margins)) // 2, baseline=baseline)
    return min(margins)


RETIRE = """
BEGIN;
SELECT pg_advisory_xact_lock(hashtextextended('statistics-projector:'||current_schema(),0));
-- An unsealed superseded generation cannot be resumed by the projector.
DELETE FROM state_statistics_head h USING state_statistics_namespaces n,state_statistics_generation g
 WHERE h.namespace=n.id AND n.published IS NULL AND g.id=1 AND g.blocked IS NULL
 AND NOT EXISTS(SELECT FROM state_statistics_invalidations)
 AND n.identity->>'generation'<>g.revision::text
 AND EXISTS(SELECT FROM state_statistics_namespaces old WHERE old.id<>n.id);
WITH eligible AS (
 SELECT n.id FROM state_statistics_namespaces n WHERE NOT EXISTS(SELECT FROM state_statistics_head h WHERE h.namespace=n.id)
 AND (n.published IS NULL OR EXISTS(SELECT FROM state_statistics_namespaces newer
      WHERE newer.published IS NOT NULL AND (newer.counts_at,newer.id)>(n.counts_at,n.id))
      OR EXISTS(SELECT FROM state_statistics_head h JOIN state_statistics_namespaces chosen ON h.namespace=chosen.id
          WHERE chosen.published IS NOT NULL AND chosen.counts_at>=n.counts_at))
)
UPDATE state_statistics_namespaces n SET retired_since=CASE WHEN n.id IN(SELECT id FROM eligible)
 THEN clock_timestamp() END WHERE (n.retired_since IS NOT NULL) IS DISTINCT FROM (n.id IN(SELECT id FROM eligible));
SELECT set_config('wfsim.statistics_rollback_seconds',:'keep',true);
DO $retire$
DECLARE victim text; tab text; removed integer;
BEGIN
 SELECT n.id INTO victim FROM state_statistics_namespaces n WHERE
 n.retired_since<=clock_timestamp()-make_interval(secs=>current_setting('wfsim.statistics_rollback_seconds')::integer)
 AND NOT EXISTS(SELECT FROM state_statistics_head h WHERE h.namespace=n.id)
 ORDER BY n.retired_since,n.id LIMIT 1;
 IF victim IS NULL THEN RETURN; END IF;
 FOREACH tab IN ARRAY ARRAY['state_statistics_checkpoints','state_statistics_obligations',
   'state_statistics_contributions','state_statistics_rollup','state_statistics_expiry'] LOOP
   EXECUTE format('DELETE FROM %I t USING (SELECT ctid FROM %I WHERE namespace=$1 LIMIT 512) b WHERE t.ctid=b.ctid',tab,tab) USING victim;
   GET DIAGNOSTICS removed=ROW_COUNT;
   IF removed>0 THEN RETURN; END IF;
 END LOOP;
 DELETE FROM state_statistics_namespaces WHERE id=victim;
END $retire$;
COMMIT;
"""


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ('root-reserve-bytes', 'data-reserve-bytes', 'operation-reserve-bytes', 'rollback-seconds'):
        parser.add_argument('--' + key, required=True, type=int)
    args = parser.parse_args()
    if min(vars(args).values()) <= 0:
        parser.error('reserves and rollback duration must be positive')
    margin = sample(args.root_reserve_bytes, args.data_reserve_bytes, args.operation_reserve_bytes)
    if margin > args.operation_reserve_bytes:
        query(RETIRE, keep=args.rollback_seconds)
    print(json.dumps({'margin_bytes': margin, 'observed_at': int(time.time())}))


if __name__ == '__main__':
    main()
