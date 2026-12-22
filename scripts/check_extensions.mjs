// Exercise the page's extension contract without a deployed bundle.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";

const noop = () => {};
const slots = Object.fromEntries(["home-partners", "weapon-partners", "bench-partners",
  "bench-sponsor", "footer-partners", "support-partners", "ext-home-banner"].map(id => [id, {
  id, hidden: true, innerHTML: "", closest() { return this.hidden; }, querySelector: () => null,
}]));
const observed = new Set(), events = [];
let notify;
const context = {
  document: { hidden: true }, location: { pathname: "/cn/" }, fetch: async () => ({ status: 404 }),
  addEventListener: noop, setInterval: noop, matchMedia: () => ({ addEventListener: noop }),
  $: id => slots[id], escHtml: String, track: (...args) => events.push(args),
  IntersectionObserver: class {
    constructor(callback) { notify = callback; }
    observe(el) { observed.add(el.id); }
    unobserve(el) { observed.delete(el.id); }
  },
};
for (const part of ["01-ext", "03-i18n", "16-support"]) {
  const source = readFileSync(new URL("../web/src/static/app/" + part + ".js", import.meta.url), "utf8");
  runInNewContext(source, context, { filename: part });
}
const { EXT, tr, PARTNERS } = runInNewContext("({ EXT, tr, PARTNERS })", context);
EXT.strings.zh = { Example: "示例" };
assert.equal(tr("Example"), "示例");
assert.equal(context.extTopbarItems(null).length, 0);
EXT.pages = {
  broken: { topbar() { throw Error(); } },
  invalid: { topbar: () => ({ path: "relative", label: "Invalid" }) },
  page: { topbar: a => ({ path: "/example", label: a ? a.name : "Example", cls: a ? "topbar-tier" : 42 }) },
  open: { open: true, path: "/open", menu: "Open" },
  custom: { entry: a => a === null && { path: "/custom", label: "Custom" } },
};
const items = account => Array.from(context.extTopbarItems(account), p => [p.path, p.label, p.cls]);
assert.deepEqual(items(null), [["/example", "Example", ""], ["/open", "Open", ""], ["/custom", "Custom", ""]]);
assert.deepEqual(items({ name: "User" }), [["/example", "User", "topbar-tier"]]);

PARTNERS.splice(0, PARTNERS.length, { id: "example" });
Object.assign(context, {
  loadVisitorRegion: noop, partnerVisible: () => true, partnerCardHtml: () => "card", bindPartnerActions: noop,
});
context.renderPartners();
assert.equal(observed.size, 6);
EXT.hooks.hideToolSponsors = () => true;
context.renderPartners();
assert.deepEqual([...observed], ["support-partners"]);
for (const el of Object.values(slots)) {
  assert.equal(el.hidden, el.id !== "support-partners");
  assert.equal(el.innerHTML === "", el.hidden);
}
// Deliver even the stale entries queued before the account loaded.
notify(Object.values(slots).map(target => ({ target, isIntersecting: true, intersectionRatio: 1 })));
assert.deepEqual(events, [["partner.view", "example_support"]]);
delete EXT.hooks.hideToolSponsors;
let mounted = 0;
EXT.hooks.homeBanner = () => "<div class='banner'>hi</div>";
EXT.hooks.homeBannerMount = () => { mounted++; };
EXT.hooks.sponsorHeadLink = (slot) => `<a data-slot="${slot}">hide</a>`;
context.renderPartners();
assert.equal(observed.size, 6);
assert.equal(slots["ext-home-banner"].hidden, false);
assert.equal(slots["ext-home-banner"].innerHTML, "<div class='banner'>hi</div>");
assert.equal(mounted, 1);
assert.equal(slots["home-partners"].innerHTML.includes('data-slot="home"'), true);
assert.equal(slots["weapon-partners"].innerHTML.includes('data-slot="weapon"'), true);
assert.equal(slots["support-partners"].innerHTML.includes('data-slot="support"'), false);
EXT.hooks.homeBanner = () => "";
context.renderPartners();
assert.equal(slots["ext-home-banner"].hidden, true);
console.log("Extension locale, navigation and partner visibility checks passed");
