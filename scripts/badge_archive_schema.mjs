// SPDX-License-Identifier: AGPL-3.0-or-later
// Render the badge archive's installation unit; this command never connects to a
// database. The tables belong to the accounts database, after accounts.sql:
//   node scripts/badge_archive_schema.mjs | sudo -u postgres psql -d wfsim_accounts -v ON_ERROR_STOP=1 -c 'SET ROLE wfsim_accounts' -f -
import {readFileSync} from 'node:fs';
import {pathToFileURL} from 'node:url';
export function badgeArchiveSchemaSql(){
 const schema=readFileSync(new URL('../worker/pg/badge_archive.sql',import.meta.url),'utf8');
 return "BEGIN;\nSET LOCAL lock_timeout='5s';\n"+schema+'\nCOMMIT;\n';
}
if(process.argv[1]&&pathToFileURL(process.argv[1]).href===import.meta.url){
 if(process.argv.length>2)throw Error('usage: badge_archive_schema.mjs');
 process.stdout.write(badgeArchiveSchemaSql());
}
