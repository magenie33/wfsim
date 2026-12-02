#!/usr/bin/env python3
"""Exercise the host sampler and bounded retirement in a disposable socket-local database."""
import argparse
import os
from pathlib import Path
import subprocess
import uuid
import statistics_maintenance as maintenance


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--large', action='store_true')
    args = parser.parse_args()
    if not Path(os.environ.get('PGHOST', '')).is_absolute():
        raise RuntimeError('set PGHOST to the isolated PostgreSQL socket directory')
    database = 'statistics_check_' + uuid.uuid4().hex
    subprocess.run(['createdb', database], check=True)
    os.environ['PGDATABASE'] = database
    sql = maintenance.query
    try:
        for name in ['schema', 'library', 'sync', 'inventory', 'build_workflows', 'board_admission', 'statistics_projection']:
            subprocess.run(['psql', '-Xq', '-v', 'ON_ERROR_STOP=1', '-f', 'worker/pg/' + name + '.sql'],
                           env={**os.environ, 'PGOPTIONS': '-c client_min_messages=warning'}, check=True,
                           stdout=subprocess.DEVNULL)
        assert maintenance.sample(1, 1, 1024) > 1024
        assert sql('SELECT baseline_allowed FROM state_statistics_disk_sample') == 't'
        assert maintenance.sample(2**62, 1, 1024) < 0
        assert sql('SELECT journal_ceiling FROM state_statistics_disk_sample') == '0'
        maintenance.sample(1, 1, 1024)
        if args.large:
            size = "SELECT pg_total_relation_size('state_statistics_journal')"
            for start in range(0, 400000, 4000):
                sql("""INSERT INTO state_statistics_journal(owner,kind,key,revision)
                     SELECT i::text,'q',jsonb_build_array(string_agg(md5(i::text||'/'||n::text),'' ORDER BY n))::text,1
                     FROM generate_series(:'start'::int,:'start'::int+3999)i CROSS JOIN generate_series(1,24)n GROUP BY i""",
                    start=start)
                if int(sql(size)) > 256 * 1024**2:
                    break
            assert int(sql(size)) > 256 * 1024**2
            touch = """SELECT statistics_touch('q','["proof"]','writer')"""
            sql(touch)
            assert sql('SELECT count(*) FROM state_statistics_invalidations') == '0'
            sql("DELETE FROM state_statistics_journal")
            assert int(sql(size)) > 256 * 1024**2
            sql(touch)
            assert sql("SELECT count(*) FROM state_statistics_journal") == '1'
            assert sql('SELECT count(*) FROM state_statistics_invalidations') == '0'
            print('PASS PostgreSQL journal above 256 MiB accepts new changes before and after draining')
        sql("""INSERT INTO state_statistics_namespaces(id,identity,counts_at,published)
        VALUES('old','{}','2020-01-01','{}'),('head','{}',NULL,NULL);
        INSERT INTO state_statistics_head VALUES(1,'head');
        INSERT INTO state_statistics_rollup SELECT 'old',i::text,1 FROM generate_series(1,513)i;""")
        def tick():
            sql(maintenance.RETIRE, keep=60)

        def rows():
            return int(sql("SELECT count(*) FROM state_statistics_rollup WHERE namespace='old'"))

        tick()
        assert rows() == 513
        assert sql("SELECT retired_since IS NULL FROM state_statistics_namespaces WHERE id='old'") == 't'
        sql("UPDATE state_statistics_namespaces SET published='{}',counts_at='2020-01-02' WHERE id='head'")
        tick()
        assert rows() == 513
        sql("UPDATE state_statistics_namespaces SET retired_since=now()-interval '1 day' WHERE id='old'")
        tick()
        assert rows() == 1
        tick()
        tick()
        assert sql("SELECT id FROM state_statistics_namespaces") == 'head'
        assert sql("SELECT namespace FROM state_statistics_head") == 'head'
        sql("""INSERT INTO state_statistics_namespaces(id,identity) VALUES('abandoned','{"generation":"123"}');
            UPDATE state_statistics_head SET namespace='abandoned';""")
        tick()
        assert sql('SELECT count(*) FROM state_statistics_head') == '0'
        assert sql("SELECT retired_since IS NULL FROM state_statistics_namespaces WHERE id='head'") == 't'
        sql("UPDATE state_statistics_namespaces SET retired_since=now()-interval '1 day' WHERE id='abandoned'")
        tick()
        assert sql("SELECT id FROM state_statistics_namespaces") == 'head'
        print('PASS measured filesystem reserve, rollback grace, bounded 512-row cleanup and active head preservation')
    finally:
        subprocess.run(['dropdb', database], check=True)


if __name__ == '__main__':
    main()
