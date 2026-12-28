// SPDX-License-Identifier: AGPL-3.0-or-later
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

export function computeCampaignsSchemaSql(target = "library") {
  if (!["accounts", "library"].includes(target)) throw Error("Expected library or accounts");
  const file = target === "accounts" ? "accounts.sql" : "schema.sql";
  const schema = readFileSync(new URL("../worker/pg/" + file, import.meta.url), "utf8");
  const first = target === "accounts" ? "relation_account_campaign_joins" : "entity_compute_campaigns";
  const start = schema.indexOf("CREATE TABLE IF NOT EXISTS " + first + " (");
  const end = "END $compute_campaigns_grants$;";
  const stop = schema.indexOf(end, start);
  if (start < 0 || stop < 0) throw Error("Missing campaign schema for " + target);
  return ["BEGIN;", "SELECT pg_catalog.set_config('search_path',pg_catalog.quote_ident(pg_catalog.current_schema())||',pg_catalog,pg_temp',true);",
    schema.slice(start, stop + end.length), "COMMIT;"].join("\n");
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) console.log(computeCampaignsSchemaSql(process.argv[2]));
