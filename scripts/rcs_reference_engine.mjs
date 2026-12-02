// Fetch the same signed native engine and data as the official compute client.
import { createHash, createPublicKey, verify } from "node:crypto";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";

const dir = process.argv[2];
const release = JSON.parse(await readFile("site/release.json", "utf8"));
const anchor = JSON.parse(await readFile("tests/rcs/reference.json", "utf8"));
const engine = process.argv[3] === "anchor" ? anchor.engine : release.engine;
if (!/^[a-f0-9]{12}$/.test(engine)) throw Error("Invalid engine identity");
const trust = await readFile("desktop/src/trust.rs", "utf8");
const keys = trust.match(/PUBLIC_KEYS[^=]*=([^;]+);/)[1].match(/[a-f0-9]{64}/g);
const base = trust.match(/DEFAULT_SOURCES[^=]*=\s*&\[\s*"([^"]+)"/)[1];
async function fetchBytes(path) {
  const reply = await fetch(base + "/" + path, { signal: AbortSignal.timeout(90000) });
  if (!reply.ok) throw Error("Native source returned " + reply.status);
  return Buffer.from(await reply.arrayBuffer());
}
const pointer = JSON.parse(await fetchBytes("engine/" + engine + ".json"));
if (!keys.some(key => verify(null, Buffer.from(pointer.signed), createPublicKey({
  key: Buffer.from("302a300506032b6570032100" + key, "hex"), format: "der", type: "spki",
}), Buffer.from(pointer.sig, "hex")))) throw Error("Invalid engine signature");
const manifest = JSON.parse(pointer.signed);
if (manifest.engine !== engine || manifest.abi !== 2) throw Error("Wrong native release");
await mkdir(dir, { recursive: true });
async function asset(entry, name) {
  if (!entry.path.startsWith("engine/" + engine + "/") || entry.path.includes("..")) throw Error("Wrong asset path");
  const data = await fetchBytes(entry.path);
  if (data.length !== entry.size || createHash("sha256").update(data).digest("hex") !== entry.sha256) throw Error("Native asset mismatch");
  await writeFile(join(dir, name), data);
  return entry.sha256;
}
const sha256 = await asset(manifest.files["aarch64-macos"], "engine.dylib");
const data_sha256 = await asset(manifest.data, "data.json");
await writeFile(join(dir, "engine.json"), JSON.stringify({ engine, file:"engine.dylib", sha256, data:"data.json", data_sha256 }));
