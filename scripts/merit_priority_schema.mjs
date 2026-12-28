// SPDX-License-Identifier: AGPL-3.0-or-later
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

export function meritPrioritySchemaSql() {
  const schema = readFileSync(new URL("../worker/pg/schema.sql", import.meta.url), "utf8");
  const ddl = schema.match(/CREATE TABLE IF NOT EXISTS state_merit_priority_tasks [^]*?END \$merit_priority_grants\$;/);
  if (!ddl) throw Error("Missing Merit priority schema");
  return ["BEGIN;", "SELECT pg_catalog.set_config('search_path',pg_catalog.quote_ident(pg_catalog.current_schema())||',pg_catalog,pg_temp',true);",
    ddl[0], "COMMIT;"].join("\n");
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) console.log(meritPrioritySchemaSql());
