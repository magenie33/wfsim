// SPDX-License-Identifier: AGPL-3.0-or-later
import { pathToFileURL } from "node:url";
import { DISPATCH_CONTROLS, resolvedDials, setDial } from "../worker/dials.js";
import { pgDb, postgresClient, POSTGRES_OPTIONS } from "../worker/db.js";

export async function dispatchPolicy(env, args) {
  const [command, key, raw] = args;
  if (command === "set" && args.length === 3 && Object.hasOwn(DISPATCH_CONTROLS, key)) {
    const { dial, scale } = DISPATCH_CONTROLS[key];
    const units = Number(raw);
    const value = Math.round(units * scale);
    if (!raw.trim() || !Number.isSafeInteger(value) || units !== value / scale) throw Error("expected a number in the control's units");
    const { actor } = await env.LIBRARY.prepare("SELECT current_user AS actor").first();
    const changed = await setDial(env, dial, value, actor);
    if (!changed.ok) throw Error(changed.error);
  } else if (command !== "show" || args.length !== 1) {
    throw Error("usage: dispatch_policy.mjs show | set <" + Object.keys(DISPATCH_CONTROLS).join("|") + "> <value>");
  }
  const { results } = await env.LIBRARY.prepare("SELECT name,value FROM state_factory_parameters").all();
  const dials = resolvedDials(env, results);
  return Object.fromEntries(Object.entries(DISPATCH_CONTROLS).map(([key, { dial, scale }]) => [key, dials[dial] / scale]));
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  if (!process.env.PG_URL) throw Error("PG_URL must name the factory database");
  const { default: postgres } = await import("./pg/node_modules/postgres/src/index.js");
  const sql = postgres(process.env.PG_URL, { ...POSTGRES_OPTIONS, max: 1 });
  try {
    console.log(JSON.stringify(await dispatchPolicy({ ...process.env, LIBRARY: pgDb(postgresClient(sql)) }, process.argv.slice(2))));
  } finally { await sql.end(); }
}
