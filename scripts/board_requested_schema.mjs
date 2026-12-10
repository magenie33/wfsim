// SPDX-License-Identifier: AGPL-3.0-or-later
// The canonical storage owner installs a fresh requested-source boundary transactionally.
import {readFileSync} from 'node:fs';
import {pathToFileURL} from 'node:url';
import {boardRequestedResultDDL} from './board_requested_result_schema.mjs';

function submitDefinition(httpRole) {
 if(!/^[a-z_][a-z0-9_]{0,62}$/.test(httpRole))throw Error('invalid requested board role');
 return readFileSync(new URL('../worker/pg/raw_inbox_retention.sql',import.meta.url),'utf8')+
  readFileSync(new URL('../worker/pg/board_requested_submit.sql',import.meta.url),'utf8')+
  'GRANT EXECUTE ON FUNCTION board_request_submit(text,text,text,text),board_request_submit(text,text,text,text,text) TO '+httpRole+';\n'+
  "DO $$ BEGIN IF EXISTS(SELECT 1 FROM pg_roles WHERE rolname='wfsim_factoryd') THEN\n"+
  "  GRANT EXECUTE ON FUNCTION board_request_submit(text,text,text,text),board_request_submit(text,text,text,text,text) TO wfsim_factoryd;\n"+
  "END IF; END $$;";
}

export function boardRequestedSubmitUpgrade({httpRole='wfsim'}={}) {
 return `BEGIN;
SET LOCAL lock_timeout='1s';
SET LOCAL statement_timeout='10s';
SELECT pg_catalog.set_config('search_path',pg_catalog.quote_ident(pg_catalog.current_schema())||',pg_catalog,pg_temp',true);
DO $$ BEGIN
 IF to_regprocedure('board_request_submit(text,text,text,text)') IS NULL THEN
  RAISE EXCEPTION 'install the requested intake before upgrading its submission target'; END IF;
END $$;
${submitDefinition(httpRole)}
COMMIT;`;
}

export function boardRequestedIntentUpgrade() {
 const source=readFileSync(new URL('../worker/pg/board_requested_partitions.sql',import.meta.url),'utf8');
 const capture=source.match(/CREATE OR REPLACE FUNCTION board_requested_partition_capture\(\)[^]*?END \$\$;/)?.[0];
 if(!capture)throw Error('missing requested partition capture');
 return `BEGIN;
SET LOCAL lock_timeout='1s';
SET LOCAL statement_timeout='10s';
SELECT pg_catalog.set_config('search_path',pg_catalog.quote_ident(pg_catalog.current_schema())||',pg_catalog,pg_temp',true);
DO $$ BEGIN
 IF to_regprocedure('board_requested_partition_capture()') IS NULL THEN
  RAISE EXCEPTION 'install requested partitions before upgrading their intent reader'; END IF;
END $$;
${capture}
COMMIT;
`;
}

export function boardRequestedAdmitUpgrade({runnerRole='wfsim_board_requested'}={}) {
 if(!/^[a-z_][a-z0-9_]{0,62}$/.test(runnerRole))throw Error('invalid requested board role');
 const source=readFileSync(new URL('../worker/pg/board_requests.sql',import.meta.url),'utf8');
 const admit=source.match(/CREATE OR REPLACE FUNCTION board_request_admit\(text,uuid\)[^]*?END \$\$;/)?.[0];
 if(!admit)throw Error('missing requested admission function');
 return `BEGIN;
SET LOCAL lock_timeout='1s';
SET LOCAL statement_timeout='10s';
SELECT pg_catalog.set_config('search_path',pg_catalog.quote_ident(pg_catalog.current_schema())||',pg_catalog,pg_temp',true);
DO $$ BEGIN
 IF to_regprocedure('board_request_admit(text,uuid)') IS NULL THEN
  RAISE EXCEPTION 'install the requested intake before upgrading its admission function'; END IF;
END $$;
${admit}
REVOKE ALL ON FUNCTION board_request_admit(text,uuid) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION board_request_admit(text,uuid) TO ${runnerRole};
COMMIT;
`;
}

export function boardRequestedSchema({httpRole='wfsim',runnerRole='wfsim_board_requested',readerRole='wfsim_board_read'}={}) {
 for(const role of [httpRole,runnerRole,readerRole])if(!/^[a-z_][a-z0-9_]{0,62}$/.test(role))throw Error('invalid requested board role');
 const body=readFileSync(new URL('../worker/pg/board_requests.sql',import.meta.url),'utf8');
 return `BEGIN;
SET LOCAL lock_timeout='1s';
SET LOCAL statement_timeout='30s';
SET LOCAL default_tablespace='wfsim_data';
SELECT pg_catalog.set_config('search_path',pg_catalog.quote_ident(pg_catalog.current_schema())||',pg_catalog,pg_temp',true);
DO $$ BEGIN
 IF (SELECT pg_get_userbyid(relowner) FROM pg_class WHERE oid='entity_weapon_builds'::regclass) IS DISTINCT FROM current_user THEN
  RAISE EXCEPTION 'requested board installation requires the canonical storage owner'; END IF;
 IF to_regclass('entity_board_requests') IS NOT NULL OR to_regclass('state_board_requests') IS NOT NULL THEN
  RAISE EXCEPTION 'requested board schema exists; an explicit upgrade is required'; END IF;
 IF NOT EXISTS(SELECT 1 FROM pg_roles WHERE rolname='${runnerRole}') THEN
  RAISE EXCEPTION 'provision the requested board runner role before installation'; END IF;
END $$;
${body}
${readFileSync(new URL('../worker/pg/board_requested_partitions.sql',import.meta.url),'utf8')}
${readFileSync(new URL('../worker/pg/board_requested_reviews.sql',import.meta.url),'utf8')}
${boardRequestedResultDDL(readerRole)}
${submitDefinition(httpRole)}
GRANT EXECUTE ON FUNCTION board_requested_review_fresh(text,text,text,text) TO ${httpRole};
GRANT SELECT ON entity_board_requests,state_board_requests TO ${httpRole};
GRANT EXECUTE ON FUNCTION board_request_claim(uuid),board_request_stage(text,uuid,text),board_request_admit(text,uuid),board_request_retry(text,uuid,text,boolean) TO ${runnerRole};
DO $$ BEGIN
 IF to_regprocedure('build_family_admit(text,bigint)') IS NOT NULL THEN
  GRANT EXECUTE ON FUNCTION build_family_claim(text),build_family_stage(text,uuid,text,text),
   build_family_retry(text,uuid,text,text),build_family_admit(text,bigint) TO ${runnerRole};
 END IF;
END $$;
GRANT EXECUTE ON FUNCTION board_requested_partition_enqueue(text,uuid),board_requested_partition_selected(text,text,boolean),board_requested_partition_activate(text,text,text,uuid) TO ${readerRole};
COMMIT;
`;
}
if(process.argv[1]&&pathToFileURL(process.argv[1]).href===import.meta.url) {
 const definition=process.argv.includes('--upgrade-intent')?boardRequestedIntentUpgrade
  :process.argv.includes('--upgrade-admit')?boardRequestedAdmitUpgrade
  :process.argv.includes('--upgrade-submit')?boardRequestedSubmitUpgrade:boardRequestedSchema;
 process.stdout.write(definition());
}
