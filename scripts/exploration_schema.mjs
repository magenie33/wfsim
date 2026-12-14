// SPDX-License-Identifier: AGPL-3.0-or-later
// Run as the library owner after requested admission and rank snapshots exist.
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
export function explorationSchemaSql() {
  const read = name => readFileSync(new URL("../worker/pg/"+name+".sql",import.meta.url),"utf8");
  const tables = read("schema").match(/CREATE TABLE IF NOT EXISTS record_private_explorations [^]*?CREATE INDEX IF NOT EXISTS exploration_ranks[^;]+;/);
  const pick = read("sync").match(/CREATE OR REPLACE FUNCTION factory_candidates\([^]*?END \$function\$;/);
  if (!tables || !pick) throw Error("Missing exploration schema");
  return ["BEGIN;", "SELECT pg_catalog.set_config('search_path',pg_catalog.quote_ident(pg_catalog.current_schema())||',pg_catalog,pg_temp',true);",tables[0],read("exploration"),pick[0],"COMMIT;"].join("\n");
}
if (process.argv[1] && import.meta.url===pathToFileURL(process.argv[1]).href) console.log(explorationSchemaSql());
