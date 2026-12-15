// SPDX-License-Identifier: AGPL-3.0-or-later
import { readFileSync } from "node:fs";
import { setTimeout as delay } from "node:timers/promises";
import { pathToFileURL } from "node:url";

export function dispatchPhaseSchema() {
  const schema = readFileSync(new URL("../worker/pg/schema.sql", import.meta.url), "utf8");
  const begin = schema.indexOf("-- Dispatch phases are a projection");
  const end = schema.indexOf("$$;", schema.indexOf("CREATE OR REPLACE FUNCTION factory_only_own_reviews", begin));
  if (begin < 0 || end < begin) throw Error("incomplete dispatch phase schema");
  return schema.slice(begin, end + 3);
}

export function rcsPriceSchema() {
  const schema = readFileSync(new URL("../worker/pg/schema.sql", import.meta.url), "utf8");
  const ddl = schema.match(/CREATE TABLE IF NOT EXISTS state_compute_rcs_prices[^]*?CREATE OR REPLACE FUNCTION factory_rcs_costs[^]*?\$\$;/);
  if (!ddl) throw Error("incomplete RCS price schema");
  return ddl[0];
}

async function main([command, engine]) {
  if (command === "install-sql" && !engine) {
    const sync = readFileSync(new URL("../worker/pg/sync.sql", import.meta.url), "utf8");
    const definitions = [
      rcsPriceSchema(),
      sync.match(/CREATE OR REPLACE FUNCTION device_points\([^]*?\$\$;/)?.[0],
      sync.match(/CREATE OR REPLACE FUNCTION factory_phase_candidates\([^]*?END \$\$;/)?.[0],
      sync.match(/CREATE OR REPLACE FUNCTION factory_candidates\([^]*?END \$function\$;/)?.[0],
      sync.match(/CREATE OR REPLACE FUNCTION factory_take_pack_rcs\([^]*?\$\$;/)?.[0],
      sync.match(/CREATE OR REPLACE FUNCTION factory_refill\([^]*?END \$\$;/)?.[0],
      sync.match(/CREATE OR REPLACE PROCEDURE board_sync_steps\([^]*?END \$\$;/)?.[0],
    ];
    if (definitions.some(value => !value)) throw Error("incomplete dispatch phase procedures");
    console.log(["BEGIN;", "SET LOCAL ROLE wfsim;", "SET LOCAL lock_timeout='2s';", dispatchPhaseSchema(),
      ...definitions, "DO $$ BEGIN IF to_regrole('wfsim_factoryd') IS NOT NULL THEN GRANT EXECUTE ON FUNCTION factory_build_phase_page(integer) TO wfsim_factoryd; GRANT SELECT ON state_compute_dispatch_build,state_compute_dispatch_phases TO wfsim_factoryd; END IF; END $$;", "COMMIT;"].join("\n"));
    return;
  }
  if (!process.env.PG_URL || !["build", "status"].includes(command) || (command === "status" && !engine))
    throw Error("use install-sql, or supply PG_URL and build | status <engine>");
  const { default: postgres } = await import("./pg/node_modules/postgres/src/index.js");
  const sql = postgres(process.env.PG_URL, { max: 1, connection: { statement_timeout: 10000, lock_timeout: 1500 } });
  try {
    if (command === "build") {
      let page = 250, fastPages = 0, retriesAtOne = 0;
      for (;;) {
        const started = Date.now();
        try {
          const [result] = await sql`SELECT factory_build_phase_page(${page}::integer) AS ready`;
          if (result.ready) break;
          retriesAtOne = 0;
          const elapsed = Date.now() - started;
          fastPages = elapsed < 250 ? fastPages + 1 : 0;
          if (fastPages >= 16) {
            page = Math.min(1000, page * 2);
            fastPages = 0;
          } else if (elapsed > 1500) {
            page = Math.max(1, Math.floor(page / 2));
          }
        } catch (error) {
          if (!["40P01","40001","55P03","57014"].includes(error.code)) throw error;
          if (page === 1 && ++retriesAtOne > 3) throw error;
          page = Math.max(1, Math.floor(page / 2));
          fastPages = 0;
          await delay(250);
        }
        await delay(20);
      }
    }
    const [progress] = await sql`SELECT ready,cursor_id FROM state_compute_dispatch_build WHERE id=1`;
    if (command === "status") {
      const at = new Date().toISOString();
      const [stock] = await sql`SELECT factory_phase_stock(${engine},${at},10000,false) AS first,
        factory_phase_stock(${engine},${at},10000,true) AS verification`;
      Object.assign(progress, stock, { count_ceiling: 10000, engine });
    }
    console.log(JSON.stringify(progress));
  } finally { await sql.end(); }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href)
  await main(process.argv.slice(2));
