const IPV4 = /^(?:25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)(?:\.(?:25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)){3}$/;

function isIP(raw) {
  if (typeof raw !== "string" || !raw || raw.length > 45) return false;
  if (IPV4.test(raw)) return true;
  if (!raw.includes(":") || raw.includes(":::") || /[^0-9a-fA-F:.]/.test(raw)) return false;
  const halves = raw.split("::");
  if (halves.length > 2) return false;
  const groups = (part) => (part ? part.split(":") : []);
  const left = groups(halves[0]);
  const right = halves.length === 2 ? groups(halves[1]) : [];
  let count = 0;
  for (const list of [left, right]) {
    for (let i = 0; i < list.length; i++) {
      const g = list[i];
      if (g.includes(".")) {
        if (list !== (halves.length === 2 ? right : left) || i !== list.length - 1 || !IPV4.test(g)) return false;
        count += 2;
      } else {
        if (!/^[0-9a-fA-F]{1,4}$/.test(g)) return false;
        count += 1;
      }
    }
  }
  return halves.length === 2 ? count < 8 : count === 8;
}

const cleanCountry = (raw) => {
  const value = String(raw || "").trim().toUpperCase();
  return /^[A-Z]{2}$/.test(value) && value !== "ZZ" ? value : "XX";
};

const firstAddress = (raw) => String(raw || "").split(",")[0].trim();

/// Only the authenticated website proxy or upstream edge may restore the public URL and address.
export function websiteRequest(request, env) {
  const edgeToken = request.headers.get("x-wfsim-edgeone");
  if (edgeToken !== null) {
    const secret = env.EDGEONE_ORIGIN_SECRET;
    if (!secret || edgeToken !== secret) {
      return new Response("forbidden", { status: 403 });
    }
    const edgeHost = String(request.headers.get("x-wfsim-edgeone-host") || "wfsim.app").trim().toLowerCase();
    if (edgeHost !== "wfsim.app" && edgeHost !== "www.wfsim.app") {
      return new Response("forbidden", { status: 403 });
    }
    const url = new URL(request.url);
    url.protocol = "https:";
    url.host = "wfsim.app";
    if (edgeHost === "www.wfsim.app") {
      return Response.redirect(url.toString(), 308);
    }
    const ip = String(request.headers.get("eo-connecting-ip") || "").trim()
      || firstAddress(request.headers.get("x-forwarded-for"))
      || String(request.headers.get("cf-connecting-ip") || "").trim();
    if (!isIP(ip)) return new Response("invalid address", { status: 400 });
    const country = cleanCountry(request.headers.get("eo-client-ipcountry"));
    const headers = new Headers(request.headers);
    headers.delete("x-wfsim-edgeone");
    headers.delete("x-wfsim-edgeone-host");
    headers.delete("x-wfsim-website");
    headers.delete("x-wfsim-website-ip");
    headers.delete("x-wfsim-website-host");
    headers.delete("x-wfsim-website-country");
    headers.delete("x-wfsim-relay");
    headers.delete("x-wfsim-client-ip");
    headers.delete("eo-connecting-ip");
    headers.delete("eo-client-ipcountry");
    headers.set("cf-connecting-ip", ip);
    headers.set("cf-ipcountry", country);
    const restored = new Request(url, new Request(request, { headers }));
    Object.defineProperty(restored, "cf", { value: { country } });
    return restored;
  }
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
  const country = cleanCountry(request.headers.get("x-wfsim-website-country"));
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
