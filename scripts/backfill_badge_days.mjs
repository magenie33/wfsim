// SPDX-License-Identifier: AGPL-3.0-or-later
// Supply a verified [from, until) interval. Preview by default, --apply to fill gaps.
//   node scripts/backfill_badge_days.mjs --from YYYY-MM-DD --until YYYY-MM-DD
import { parseArgs } from "node:util";
import { backfillDays } from "../worker/badges.js";
import { pgDb } from "../worker/db.js";
import { answer, close } from "./db.mjs";

const { values } = parseArgs({ options: {
  from: { type: "string" }, until: { type: "string" }, apply: { type: "boolean" },
} });
const database = (name) => pgDb({
  async query(text, params) {
    const response = await answer(text, params, name);
    if (!response.success) throw new Error(response.errors[0].message);
    const [result] = response.result;
    return { rows: result.results, affected: result.meta.changes };
  },
});
try {
  const env = { ACCOUNTS: database("accounts"), LIBRARY: database("library") };
  const result = await backfillDays(env, values);
  console.log(JSON.stringify(result));
  if (result.days.some((d) => d.waiting)) process.exitCode = 2;
} finally {
  await close();
}
