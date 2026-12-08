// SPDX-License-Identifier: AGPL-3.0-or-later
import { createPublicKey, verify } from "node:crypto";
import { readFile } from "node:fs/promises";
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

const trust = await readFile("desktop/src/trust.rs", "utf8");
const keys = trust.match(/PUBLIC_KEYS[^=]*=([^;]+);/)[1].match(/[a-f0-9]{64}/g);
const sources = [...trust.match(/DEFAULT_SOURCES[^=]*=\s*&\[([^\]]+)\]/)[1].matchAll(/"(https:[^"]+)"/g)]
  .map(match => match[1]);
// The accelerated endpoint serves the same bucket when its regional route is unavailable.
const downloadSources = sources.flatMap(source => {
  const accelerated = source.replace(/\.cos\.[a-z0-9-]+\.myqcloud\.com$/, ".cos.accelerate.myqcloud.com");
  return process.env.RCS_COS_FALLBACK === "1" && accelerated !== source ? [source, accelerated] : [source];
});
export async function fetchBytes(path) {
  const failures = [];
  for (const source of downloadSources) {
    try {
      const reply = await fetch(source + "/" + path, { signal: AbortSignal.timeout(90000) });
      if (!reply.ok) throw Error("HTTP " + reply.status);
      if (reply.headers.get("content-type")?.includes("text/html")) throw Error("unexpected HTML response");
      return Buffer.from(await reply.arrayBuffer());
    } catch (error) { failures.push(source + ": " + error.message); }
  }
  throw Error("Native asset unavailable: " + failures.join(", "));
}
export async function signedEngine(engine) {
  if (!/^[a-f0-9]{12}$/.test(engine)) throw Error("Invalid engine identity");
  return verifySignedEngine(engine, JSON.parse(await fetchBytes("engine/" + engine + ".json")));
}

export function verifySignedEngine(engine, pointer) {
  if (!keys.some(key => verify(null, Buffer.from(pointer.signed), createPublicKey({
    key: Buffer.from("302a300506032b6570032100" + key, "hex"), format: "der", type: "spki",
  }), Buffer.from(pointer.sig, "hex")))) throw Error("Invalid engine signature");
  const manifest = JSON.parse(pointer.signed);
  if (manifest.engine !== engine || manifest.abi !== 2) throw Error("Wrong native release");
  return manifest;
}


if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const manifest = verifySignedEngine(process.argv[2], JSON.parse(readFileSync(0, "utf8")));
  console.log(JSON.stringify(manifest));
}
