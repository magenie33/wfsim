// SPDX-License-Identifier: AGPL-3.0-or-later
// Install the request handoff independently on the canonical owner's existing database.
import {readFileSync} from 'node:fs';
import {pathToFileURL} from 'node:url';

export function boardRequestedResultDDL(readerRole) {
 if(typeof readerRole!=='string'||!/^[a-z_][a-z0-9_]{0,62}$/.test(readerRole))throw Error('invalid ranking reader role');
 return readFileSync(new URL('../worker/pg/board_requested_results.sql',import.meta.url),'utf8')+
  'GRANT EXECUTE ON FUNCTION board_requested_result_take(uuid,text) TO '+readerRole+';\n';
}
export function boardRequestedResultUpgrade({schema='public',readerRole='wfsim_board_read',tablespace='wfsim_data'}={}) {
 for(const name of [schema,tablespace])if(!/^[a-z_][a-z0-9_]{0,62}$/.test(name))throw Error('invalid installation name');
 return `BEGIN;
SET LOCAL lock_timeout='1s';
SET LOCAL statement_timeout='10s';
SET LOCAL default_tablespace='${tablespace}';
SELECT pg_catalog.set_config('search_path','${schema},pg_catalog,pg_temp',true);
DO $$ BEGIN
 IF (SELECT pg_get_userbyid(relowner) FROM pg_class WHERE oid='entity_weapon_builds'::regclass) IS DISTINCT FROM current_user THEN
  RAISE EXCEPTION 'requested ranking handoff requires the canonical storage owner'; END IF;
END $$;
${boardRequestedResultDDL(readerRole)}
COMMIT;
`;
}
export function boardRequestedResultFunctionUpgrade({schema='public',readerRole='wfsim_board_read'}={}) {
 if(typeof schema!=='string'||!/^[a-z_][a-z0-9_]{0,62}$/.test(schema))throw Error('invalid installation name');
 if(typeof readerRole!=='string'||!/^[a-z_][a-z0-9_]{0,62}$/.test(readerRole))throw Error('invalid ranking reader role');
 const source=readFileSync(new URL('../worker/pg/board_requested_results.sql',import.meta.url),'utf8');
 const take=source.match(/CREATE OR REPLACE FUNCTION board_requested_result_take\(uuid,text\)[^]*?END \$\$;/)?.[0];
 if(!take)throw Error('missing requested result handoff function');
 return `BEGIN;
SET LOCAL lock_timeout='1s';
SET LOCAL statement_timeout='10s';
SELECT pg_catalog.set_config('search_path','${schema},pg_catalog,pg_temp',true);
DO $$ BEGIN
 IF to_regprocedure('board_requested_result_take(uuid,text)') IS NULL THEN
  RAISE EXCEPTION 'install requested ranking handoff before upgrading its reader'; END IF;
END $$;
${take}
REVOKE ALL ON FUNCTION board_requested_result_take(uuid,text) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION board_requested_result_take(uuid,text) TO ${readerRole};
COMMIT;
`;
}
if(process.argv[1]&&pathToFileURL(process.argv[1]).href===import.meta.url) {
 process.stdout.write(process.argv.includes('--upgrade-function')?boardRequestedResultFunctionUpgrade():boardRequestedResultUpgrade());
}
