// Immutable simulation inputs for the reference job; only anonymous prices leave the runner.
import { readFile, writeFile } from "node:fs/promises";
import { computationId } from "../worker/computation_input.js";
import { query, close } from "./db.mjs";

const [action, engine, model, file] = process.argv.slice(2);
if (!/^[a-f0-9]{12}$/.test(engine) || !/^[a-f0-9]{64}$/.test(model)) throw Error("Invalid reference version");
async function refresh() {
  const [result] = await query("SELECT rcs_reference_refresh(?, ?) AS active", [engine,model]);
  console.log("Validated reference families:", result.active);
}

try {
  if (action === "store") {
    const receipt = JSON.parse(await readFile(file, "utf8"));
    if (receipt.engine !== engine || receipt.model !== model || !Number.isFinite(receipt.scale) || receipt.scale <= 0) throw Error("Reference version changed");
    if (receipt.prices.length && !receipt.qualified) throw Error("Reference validation failed");
    const live = await fetch("https://wfsim.app/release.json", {cache:"no-store"});
    if (!live.ok || (await live.json()).engine !== engine) throw Error("Served engine changed");
    const rows = receipt.prices.map(({task,rcs_ms}) => ({task,rcs_ms}));
    const [result] = await query("SELECT rcs_reference_store(?, ?, (?::text)::jsonb) AS added", [engine,model,JSON.stringify(rows)]);
    console.log("New reference prices:", result.added);
    if (Number(result.added)>0) await refresh();
  } else {
    let rows;
    if (action === "sample") {
      rows = [];
      for (const request of JSON.parse(await readFile("tests/gas/rows.json", "utf8"))) {
        rows.push({id: await computationId("simulate",request),request});
      }
    } else if (action === "queue") {
      await refresh();
      rows = await query("SELECT * FROM rcs_reference_inputs(?, ?)", [engine,model]);
    } else throw Error("Expected sample, queue or store");
    const tasks = {};
    for (const {id,request} of rows) {
      const row = typeof request === "string" ? JSON.parse(request) : request;
      if (await computationId("simulate",row) !== id) throw Error("Computation identity mismatch");
      tasks[id] = row;
    }
    await writeFile(file, JSON.stringify(tasks), {mode:0o600});
  }
} finally { await close(); }
