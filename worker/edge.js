// THE EDGE WORKER — wfsim.app's front door, run where the reader is.
//
// The site's own files (worker/pages.js) are answered here; everything that
// needs a database goes to the placed worker (worker/index.js) through the
// BACKEND service binding. One worker cannot be both: Smart Placement moves the
// WHOLE script near its Postgres, and with it the page and the engine every
// reader downloads — docs/WASM.md §"Two workers".
import { edgeServe } from "./pages.js";
import { websiteRequest } from "./website_proxy.js";

const CDN_CORS = {
  "access-control-allow-origin": "*",
  "access-control-allow-methods": "GET, HEAD, OPTIONS",
  "access-control-expose-headers": "ETag, Content-Length",
};

async function serveCdn(request, env, ctx) {
  if (request.method === "OPTIONS") {
    return new Response(null, { status: 204, headers: { ...CDN_CORS, "access-control-max-age": "86400" } });
  }
  if (request.method !== "GET" && request.method !== "HEAD") {
    return new Response("method not allowed", { status: 405, headers: CDN_CORS });
  }
  if (!env.PUBLIC) return new Response("unavailable", { status: 503, headers: CDN_CORS });
  const key = decodeURIComponent(new URL(request.url).pathname).replace(/^\/+/, "");
  if (!key || key.includes("..")) return new Response("not found", { status: 404, headers: CDN_CORS });
  const cache = typeof caches !== "undefined" ? caches.default : null;
  const cacheReq = new Request(request.url, { method: "GET" });
  const hit = cache && await cache.match(cacheReq);
  if (hit) {
    const inm = request.headers.get("if-none-match");
    if (inm && hit.headers.get("etag") === inm) {
      return new Response(null, { status: 304, headers: hit.headers });
    }
    return request.method === "HEAD" ? new Response(null, { status: hit.status, headers: hit.headers }) : hit;
  }
  const obj = request.method === "HEAD" ? await env.PUBLIC.head(key) : await env.PUBLIC.get(key);
  if (!obj) return new Response("not found", { status: 404, headers: { ...CDN_CORS, "cache-control": "public, max-age=30" } });
  const headers = new Headers(CDN_CORS);
  if (typeof obj.writeHttpMetadata === "function") obj.writeHttpMetadata(headers);
  if (!headers.has("content-type")) headers.set("content-type", "application/octet-stream");
  if (!headers.has("cache-control")) headers.set("cache-control", "public, max-age=30");
  if (obj.httpEtag) headers.set("etag", obj.httpEtag);
  if (typeof obj.size === "number") headers.set("content-length", String(obj.size));
  const inm = request.headers.get("if-none-match");
  if (inm && obj.httpEtag && inm === obj.httpEtag) {
    return new Response(null, { status: 304, headers });
  }
  if (request.method === "HEAD") return new Response(null, { status: 200, headers });
  const res = new Response(obj.body, { status: 200, headers });
  if (cache && ctx && ctx.waitUntil) ctx.waitUntil(cache.put(cacheReq, res.clone()));
  return res;
}

export default {
  async fetch(request, env, ctx) {
    // Keep non-read request bodies untouched so BACKEND can read them if edgeServe passes through.
    const probe = request.method === "GET" || request.method === "HEAD"
      ? request
      : new Request(request.url, { method: request.method, headers: request.headers });
    const restored = websiteRequest(probe, env);
    if (restored instanceof Response) return restored;
    const url = new URL(restored.url);
    if (url.host === "www.wfsim.app") {
      url.protocol = "https:";
      url.host = "wfsim.app";
      return Response.redirect(url.toString(), 308);
    }
    if (url.host === "cdn.wfsim.app") return serveCdn(restored, env, ctx);
    return (await edgeServe(restored, env)) || env.BACKEND.fetch(request);
  },
};
