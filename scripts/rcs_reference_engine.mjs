// Fetch the same signed native engine and data as the official compute client.
import { createHash } from "node:crypto";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";

import { fetchBytes, signedEngine } from "./signed_engine.mjs";

const dir = process.argv[2];
const release = JSON.parse(await readFile("site/release.json", "utf8"));
const anchor = JSON.parse(await readFile("tests/rcs/reference.json", "utf8"));
const engine = process.argv[3] === "anchor" ? anchor.engine : release.engine;
if (!/^[a-f0-9]{12}$/.test(engine)) throw Error("Invalid engine identity");
const manifest = await signedEngine(engine);
const library = manifest.files?.["aarch64-macos"];
if (!library) throw Error("Engine " + engine + " is missing required aarch64-macos library");
await mkdir(dir, { recursive: true });
async function asset(entry, name) {
  if (!entry.path.startsWith("engine/" + engine + "/") || entry.path.includes("..")) throw Error("Wrong asset path");
  const data = await fetchBytes(entry.path);
  if (data.length !== entry.size || createHash("sha256").update(data).digest("hex") !== entry.sha256) throw Error("Native asset mismatch");
  await writeFile(join(dir, name), data);
  return entry.sha256;
}
const sha256 = await asset(library, "engine.dylib");
const data_sha256 = await asset(manifest.data, "data.json");
await writeFile(join(dir, "engine.json"), JSON.stringify({ engine, file:"engine.dylib", sha256, data:"data.json", data_sha256 }));
