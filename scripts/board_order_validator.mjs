// SPDX-License-Identifier: AGPL-3.0-or-later
// Served-engine WASM validator for declarative board orders and autofill:
// checks candidate `(record, ruler, mode)` rows through the exact `/api/board/order`
// door that volunteer clients execute, eliminating admission drift between the
// queue producer and the engine.
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { loadEngine } from "./wasm_engine.mjs";

const REPO_ROOT = path.resolve(
  path.dirname(new URL(import.meta.url).pathname.replace(/^\/(\w:)/, "$1")),
  "..",
);
const DEFAULT_RELEASE_URL = process.env.RELEASE_URL || "https://wfsim.app/release.json";
const DEFAULT_PKG_BASE_URL = process.env.WFSIM_PKG_BASE_URL || new URL("/pkg", DEFAULT_RELEASE_URL).href;
const DEFAULT_CACHE_DIR = path.join(os.tmpdir(), "wfsim-order-validator");
const SAFE_FILE = /^[A-Za-z0-9._-]+$/;
const FETCH_MS = 20_000;
const RETRY_MS = 60_000;

function localFilesForEngine(rootDir, targetEngine) {
  if (!rootDir) return null;
  try {
    const releasePath = path.join(rootDir, "site", "release.json");
    if (!fs.existsSync(releasePath)) return null;
    const rel = JSON.parse(fs.readFileSync(releasePath, "utf8"));
    if (targetEngine && rel.engine !== targetEngine) return null;
    if (!SAFE_FILE.test(String(rel.wasm || ""))) return null;
    const pkgDir = path.join(rootDir, "site", "pkg");
    const js = path.join(pkgDir, `wfsim_wasm.${rel.wasm}.js`);
    const wasm = path.join(pkgDir, `wfsim_wasm_bg.${rel.wasm}.wasm`);
    const packs = (Array.isArray(rel.packs) ? rel.packs : [])
      .filter((f) => typeof f === "string" && f.startsWith("pack.data.") && SAFE_FILE.test(f))
      .map((f) => path.join(pkgDir, f));
    if (!packs.length || !fs.existsSync(js) || !fs.existsSync(wasm) || packs.some((p) => !fs.existsSync(p))) {
      return null;
    }
    return { engine: rel.engine, js, wasm, packs };
  } catch {
    return null;
  }
}

async function fetchFileCached(fetchImpl, baseUrl, fileName, dir) {
  if (!SAFE_FILE.test(fileName)) throw new Error(`invalid_pkg_file:${fileName}`);
  const dest = path.join(dir, fileName);
  if (fs.existsSync(dest) && fs.statSync(dest).size > 0) return dest;
  fs.mkdirSync(dir, { recursive: true });
  const url = `${baseUrl.replace(/\/$/, "")}/${fileName}`;
  const res = await fetchImpl(url, { signal: AbortSignal.timeout(FETCH_MS) });
  if (!res.ok) throw new Error(`pkg_fetch_${res.status}:${fileName}`);
  const buf = Buffer.from(await res.arrayBuffer());
  if (!buf.length) throw new Error(`pkg_empty:${fileName}`);
  const tmp = `${dest}.${process.pid}.${Date.now()}.tmp`;
  fs.writeFileSync(tmp, buf);
  fs.renameSync(tmp, dest);
  return dest;
}

async function remoteFilesForEngine(fetchImpl, releaseUrl, pkgBaseUrl, cacheDir, targetEngine) {
  const res = await fetchImpl(releaseUrl, { signal: AbortSignal.timeout(FETCH_MS) });
  if (!res.ok) throw new Error(`release_fetch_${res.status}`);
  const rel = await res.json();
  if (!rel || typeof rel.engine !== "string" || !SAFE_FILE.test(rel.engine)) {
    throw new Error("release_missing_engine");
  }
  if (targetEngine && rel.engine !== targetEngine) {
    throw new Error(`release_engine_mismatch:${rel.engine}!=${targetEngine}`);
  }
  if (typeof rel.wasm !== "string" || !SAFE_FILE.test(rel.wasm)) {
    throw new Error("release_missing_wasm");
  }
  const dataPacks = (Array.isArray(rel.packs) ? rel.packs : [])
    .filter((f) => typeof f === "string" && f.startsWith("pack.data.") && SAFE_FILE.test(f));
  if (!dataPacks.length) throw new Error("release_missing_data_pack");

  const dir = path.join(cacheDir, rel.engine);
  const jsName = `wfsim_wasm.${rel.wasm}.js`;
  const wasmName = `wfsim_wasm_bg.${rel.wasm}.wasm`;
  const [js, wasm, ...packs] = await Promise.all([
    fetchFileCached(fetchImpl, pkgBaseUrl, jsName, dir),
    fetchFileCached(fetchImpl, pkgBaseUrl, wasmName, dir),
    ...dataPacks.map((name) => fetchFileCached(fetchImpl, pkgBaseUrl, name, dir)),
  ]);
  return { engine: rel.engine, js, wasm, packs };
}

export function createServedOrderValidator({
  releaseUrl = DEFAULT_RELEASE_URL,
  pkgBaseUrl = DEFAULT_PKG_BASE_URL,
  cacheDir = DEFAULT_CACHE_DIR,
  localRoot = REPO_ROOT,
  fetchImpl = fetch,
  loadEngineImpl = loadEngine,
  maxCacheEntries = 50_000,
  log = () => {},
} = {}) {
  let targetEngine = "";
  let loadedEngine = "";
  let activeApi = null;
  let loadPromise = null;
  let retryAfter = 0;
  const cache = new Map();

  const clear = () => {
    loadedEngine = "";
    activeApi = null;
    loadPromise = null;
    retryAfter = 0;
    cache.clear();
  };

  const ensureLoaded = async (engineHint = "") => {
    const want = typeof engineHint === "string" && engineHint.trim() ? engineHint.trim() : targetEngine;
    if (want && want !== targetEngine) {
      targetEngine = want;
      if (loadedEngine && loadedEngine !== want) clear();
    }
    if (activeApi && (!targetEngine || loadedEngine === targetEngine)) return activeApi;
    const now = Date.now();
    if (retryAfter > now) return null;
    if (!loadPromise) {
      loadPromise = (async () => {
        try {
          const files = localFilesForEngine(localRoot, targetEngine)
            || await remoteFilesForEngine(fetchImpl, releaseUrl, pkgBaseUrl, cacheDir, targetEngine);
          const instance = loadEngineImpl({ files, onlyData: true });
          activeApi = instance.api;
          loadedEngine = files.engine;
          retryAfter = 0;
          cache.clear();
          return activeApi;
        } catch (err) {
          retryAfter = Date.now() + RETRY_MS;
          log("orderValidator", "unavailable", targetEngine || "latest", err?.message || String(err));
          return null;
        } finally {
          loadPromise = null;
        }
      })();
    }
    return loadPromise;
  };

  return {
    changed: (nextEngine = "") => {
      const clean = typeof nextEngine === "string" ? nextEngine.trim() : "";
      if (clean !== targetEngine) {
        targetEngine = clean;
        clear();
      }
    },
    stats: () => ({ targetEngine, loadedEngine, ready: !!activeApi, cacheSize: cache.size }),
    validate: async (record, ruler, mode, identity = "") => {
      const api = await ensureLoaded();
      if (!api) return true;
      const key = `${identity || JSON.stringify(record)}|${ruler}|${mode}`;
      const hit = cache.get(key);
      if (hit !== undefined) return hit;
      let ok = false;
      try {
        const res = api("/api/board/order", { record, ruler, mode });
        ok = Boolean(res && res.ok === true);
      } catch {
        ok = false;
      }
      if (cache.size >= maxCacheEntries) {
        cache.delete(cache.keys().next().value);
      }
      cache.set(key, ok);
      return ok;
    },
  };
}
