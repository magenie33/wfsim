import { isIP } from "node:net";

/// Only the authenticated website proxy may restore the public URL and address.
export function websiteRequest(request, env) {
  const token = request.headers.get("x-wfsim-website");
  if (!token) return request;
  const host = request.headers.get("x-wfsim-website-host") || "wfsim.app";
  const secret = host === "wfsim.app" ? env.WEBSITE_PROXY_SECRET
    : host === "cn.wfsim.app" ? env.RELAY_SECRET : null;
  if (!secret || token !== secret) {
    return new Response("forbidden", { status: 403 });
  }
  const ip = request.headers.get("x-wfsim-website-ip") || "";
  if (!isIP(ip)) return new Response("invalid address", { status: 400 });
  const rawCountry = String(request.headers.get("x-wfsim-website-country") || "").trim().toUpperCase();
  const country = /^[A-Z]{2}$/.test(rawCountry) && rawCountry !== "ZZ" ? rawCountry : "XX";
  const url = new URL(request.url);
  url.protocol = "https:";
  url.host = host;
  const headers = new Headers(request.headers);
  headers.delete("x-wfsim-website");
  headers.delete("x-wfsim-website-ip");
  headers.delete("x-wfsim-website-host");
  headers.delete("x-wfsim-website-country");
  headers.delete("x-wfsim-relay");
  headers.delete("x-wfsim-client-ip");
  headers.set("cf-connecting-ip", ip);
  headers.set("cf-ipcountry", country);
  const restored = new Request(url, new Request(request, { headers }));
  // The proxy's country is not the reader's unless a verified upstream edge supplied it.
  Object.defineProperty(restored, "cf", { value: { country } });
  return restored;
}
