// ---- EXTENSIONS ----------------------------------------------------------------
//
// docs/UI.md §Extensions. What a deployment mounts beyond the calculator: one
// script served behind `/api/cloud/`, which registers pages, strings and hooks
// here and draws with the page's own helpers. With nothing behind that door — a
// dev server, a fork, the desktop shell — nothing mounts and the calculator is
// whole, so no line of this page may assume an extension is there.

const EXT = {
  /// kind -> { path, view, title, nav, open, settings, available(), load(),
  /// render(account), shown(main) }: a page drawn in `#auth-page`.
  pages: {},
  /// lang -> { English source: that language's string }, read by `tr`.
  strings: {},
  /// name -> function, called through `extHook`.
  hooks: {},
};

/// A HOOK THAT THROWS IS A HOOK THAT IS NOT THERE: an extension's failure never
/// reaches the calculator.
async function extHook(name, ...args) {
  const f = EXT.hooks[name];
  if (!f) return undefined;
  try { return await f(...args); } catch (_) { return undefined; }
}
/// …and one whose answer is needed while drawing, which may not wait.
function extHookNow(name, ...args) {
  const f = EXT.hooks[name];
  if (!f) return undefined;
  try { return f(...args); } catch (_) { return undefined; }
}
const extKindOf = (path) => Object.keys(EXT.pages).find((k) => EXT.pages[k].path === path) || null;

/// Entries may depend on the account; a failed extension adds no links.
function extMenuItems(account) {
  return Object.values(EXT.pages).flatMap((p) => {
    try {
      const item = p.entry ? p.entry(account) : p.menu && (account || p.open) ? { path: p.path, label: p.menu } : null;
      return item && typeof item.path === "string" && item.path.startsWith("/") && typeof item.label === "string" ? [item] : [];
    } catch (_) { return []; }
  });
}

function extTopbarItems(account) {
  return Object.values(EXT.pages).flatMap((p) => {
    try {
      const item = p.topbar ? p.topbar(account)
        : account ? null : p.entry ? p.entry(null) : p.menu && p.open ? { path: p.path, label: p.menu } : null;
      if (!item || typeof item.path !== "string" || !item.path.startsWith("/") || typeof item.label !== "string") return [];
      return [{ path: item.path, label: item.label, cls: typeof item.cls === "string" ? item.cls : "" }];
    } catch (_) { return []; }
  });
}

function renderExtTopbar(topItems) {
  const links = topItems.map((p) =>
    `<a class="topbar-page${p.cls ? " " + escHtml(p.cls) : ""}" href="${escHtml(p.path)}?from=topbar">${aT(p.label)}</a>`).join("");
  const mobile = $("topmenu-ext");
  if (mobile) {
    mobile.hidden = !topItems.length;
    mobile.innerHTML = links;
  }
  return links;
}

/// Outbound clicks from extension markup declare their subject via `data-ext-out`.
if (typeof document.addEventListener === "function") {
  const trackExtOut = (e) => {
    const a = e.target && e.target.closest && e.target.closest("[data-ext-out]");
    const out = a && a.dataset && a.dataset.extOut;
    if (out && /^[a-z0-9_]{1,48}$/.test(out)) track("door.out", out);
  };
  document.addEventListener("click", trackExtOut);
  document.addEventListener("auxclick", (e) => { if (e.button === 1) trackExtOut(e); });
}

/// Bound extension fetches so a stalled network never blocks routing.
const EXT_TIMEOUT_MS = 5000;
/// Once settled, a route starts synchronously as it always has.
let extSettled = false;
/// MOUNTED ONCE, BEFORE THE FIRST ROUTE: `route` waits on this only for paths
/// no built-in route owns, so a stalled extension never blocks built-in pages.
/// A SERVER ERROR IS TRIED ONCE MORE: without the bundle the page lives a whole
/// session with no paid pages and no marks beside a name. A 503 is a site with
/// no paid half, and asking it twice only delays the first route.
let extReady = (async () => {
  for (let tries = 0; tries < 2; tries++) {
    let r = null;
    const opts = typeof timeoutSignal === "function"
      ? { credentials: "same-origin", signal: timeoutSignal(EXT_TIMEOUT_MS) }
      : { credentials: "same-origin" };
    try { r = await fetch("/api/cloud/page.js", opts); } catch (_) { return; }
    if (r.ok && /javascript/.test(r.headers.get("content-type") || "")) {
      const s = document.createElement("script");
      const bootScript = document.querySelector("script[nonce]");
      if (bootScript) s.nonce = bootScript.nonce;
      try { s.textContent = await r.text(); } catch (_) { return; }
      document.head.appendChild(s);
      return;
    }
    if (r.status < 500 || r.status === 503) return;
    await new Promise((res) => setTimeout(res, 1500));
  }
})().finally(() => { extSettled = true; });
