#!/usr/bin/env python3
"""Package the in-browser builder into site/ (docs/WASM.md phase 4).

Steps:
  1. cargo build --release -p wfsim-wasm --target wasm32-unknown-unknown
  2. wasm-bindgen --target no-modules  ->  site/app/pkg/
  3. wasm-opt -Oz (if available; optional)
  4. copy web/src/static/{index.html,style.css,worker.js,logo.svg,nona.svg,pol/} -> site/,
     and app.js joined from web/src/static/app/*.js
  5. inject <script>window.WFSIM_WASM = true;</script> into the copied
     index.html — that flag flips app.js's api() from fetch to worker RPC.
  6. write site/_headers and site/_redirects (what the edge is told about each
     path — see ship_edge_config)
  7. derive site/img/ from the art cache (same-origin art, downscaled to
     webp — see ship_art)
  8. prerender one HTML file per weapon (its own title/description/OG plus a
     crawler-visible summary and its board standing), the /weapons roster that
     links to them, and sitemap.xml + robots.txt — see prerender() for why a
     single shell was not enough.

wrangler already serves site/ at wfsim.app, so after this script the builder
lives at wfsim.app/ and every simulation runs on the visitor's own CPU.

Prereqs: rustup target add wasm32-unknown-unknown;
         cargo install wasm-bindgen-cli --version <matching Cargo.lock>.
"""

import calendar
import concurrent.futures
import functools
import hashlib
import html as html_mod
import json
import os
import re
import shutil
import subprocess
import threading
import sys
import time
from datetime import datetime, timezone
from pathlib import Path
from urllib.parse import quote
from xml.etree import ElementTree as xml_tree

import yaml

# THE C LOADER WHERE THERE IS ONE — measured 9.3x on this tree's own yaml, and
# `data/` is parsed several times a build: every weapon for the roster, every
# file again for the parse check, the board on top of that. It is the same
# parser behind the identical safe subset, so what it refuses and what it
# produces are unchanged; a Python built without libyaml falls back and is
# merely slower.
YAML_LOADER = getattr(yaml, "CSafeLoader", yaml.SafeLoader)


def yload(text: str):
    """`yaml.safe_load`, through whichever loader this Python has."""
    return yaml.load(text, Loader=YAML_LOADER)


# Same question, one answer: the fetcher decides what counts as an image and
# this gate refuses anything it would have rejected.
from fetch_images import is_image
import data_packs
import mechanics_site
from ping_indexnow import INDEXNOW_KEY, sitemap_lastmod
import rust_tokens

ROOT = Path(__file__).resolve().parent.parent
STATIC = ROOT / "web" / "src" / "static"
APP = ROOT / "site"
WASM = ROOT / "target" / "wasm32-unknown-unknown" / "release" / "wfsim_wasm.wasm"
# `wasm-bindgen` writes HERE, and `ship_wasm_pkg` publishes content-addressed
# copies into `site/pkg/`. Not straight into `site/`, because the names there
# carry a digest and the gate below has to be able to ask "is this the same
# module" of a path that does not move.
WASM_PKG = ROOT / "target" / "wasm-pkg"
SITE = "https://wfsim.app"
BOARD_CATALOG = SITE + "/api/board/pages/catalog"


def app_source() -> str:
    """`app.js`: every `web/src/static/app/*.js`, joined in filename order with
    nothing between them — the same join as `web/build.rs`. Everything that
    reads, hashes or publishes `app.js` goes through this."""
    parts = sorted((STATIC / "app").glob("*.js"))
    if not parts:
        sys.exit("web/src/static/app/: no parts — app.js would be empty")
    return b"".join(p.read_bytes() for p in parts).decode("utf-8")


def past_the_scanner(do):
    """Do one file write, past a real-time scanner holding the file.

    THIS SCRIPT WRITES ~1,200 FILES IN TWO BURSTS — the art, then a page per
    weapon — and Windows real-time scanning takes a handle on what was just
    written. The collision surfaces as `EINVAL` out of `open`, at a DIFFERENT
    file every run, and the same path succeeds a moment later. Retrying is the
    whole fix; without it a build dies two thirds of the way through and the
    wasm rebuild goes with it.
    """
    for attempt in range(6):
        try:
            return do()
        except OSError:
            if attempt == 5:
                raise
            time.sleep(0.2 * (attempt + 1))


def equipment_slots() -> list[dict]:
    """`data/equipment_slots.yaml`, in the order it declares."""
    return yaml.safe_load((ROOT / "data" / "equipment_slots.yaml").read_text(encoding="utf-8"))["slots"]


def roster() -> list[dict]:
    """The weapons that get a page: one per WEAPON, not per form.

    `default_form` is the arsenal's form and therefore the roster row
    (engine::data::weapons::roster does the same filter) — a bow's tapped shot
    and an Incarnon form are forms of a weapon, not separate pages.
    """
    # A FORM MAY BE THE DEFAULT, and a form states only what DIFFERS from its
    # weapon (`data::weapons::INHERITED`). The Nataruk is the case: its arsenal
    # shows the PERFECT shot, so `default_form` sits on an entry that inherits
    # its class, slot and mastery rank — and this loader read the yaml raw and
    # died on the missing `class`. The engine merges before it
    # reads; so does this now.
    inherited = (
        "slot", "class", "mod_pools", "mastery_rank", "max_rank", "accuracy",
        "disposition", "polarities", "exilus_polarity", "riven_family",
        "internal_name", "noise", "magazine", "reload_seconds", "ammo_type",
        "ammo_max", "ammo_pickup", "traits", "deployment", "no_resupply",
    )
    specs = {}
    for f in sorted((ROOT / "data" / "weapons").rglob("*.yaml")):
        spec = yload(f.read_text(encoding="utf-8"))
        specs[spec["id"]] = spec
    out = []
    for spec in specs.values():
        if not spec.get("default_form"):
            continue
        parent = specs.get(spec.get("inherits"))
        if parent:
            spec = dict(spec)
            for k in inherited:
                if k not in spec and k in parent:
                    spec[k] = parent[k]
        out.append(spec)
    return sorted(out, key=lambda s: s["name"])


def wiki_name(name: str) -> str:
    """The WIKI PAGE name behind a display name.

    A display name may carry a parenthesised qualifier that is OURS, not part
    of the page: "Larkspur Prime (Atmosphere)" is one weapon on the wiki with
    two stat columns, and we ship the ground one. The wiki has no page by that
    name, so every URL — the page path, the OG card, the outbound link — is
    built from the bare name. `wikiSlug` in app.js splits on the same " (".
    """
    return name.split(" (")[0]


def wiki_slug(name: str) -> str:
    """The wiki page name as a path segment."""
    return wiki_name(name).replace(" ", "_")


@functools.lru_cache(maxsize=1)
def _slug_ids() -> dict:
    """Weapon ids sharing each wiki slug, in stable order."""
    own: dict = {}
    for s in roster():
        g = wiki_slug(s["name"])
        own.setdefault(g, []).append(s["id"])
    return {g: sorted(ids) for g, ids in own.items()}


def url_slug(spec: dict) -> str:
    """Unique wiki names are paths; shared names use each entry's full id.

    `weaponSlug` in the page and headless client uses the same rule.
    """
    g = wiki_slug(spec["name"])
    return spec["id"] if len(_slug_ids().get(g, ())) > 1 else g


def legacy_url_slug(spec: dict) -> str | None:
    """A shared wiki-name alias keeps pointing at its original owner."""
    g = wiki_slug(spec["name"])
    ids = _slug_ids().get(g, ())
    return g if len(ids) > 1 and ids[0] == spec["id"] else None


def url_path(path: str) -> str:
    """A path as a URL states it. `Ack_&_Brunt` is a legal file name and not a
    legal sitemap `<loc>`, and the host 307s the raw `&` to `%26`, so a page
    whose canonical kept it named a redirect."""
    return quote(path, safe="/")


def wiki_path(spec: dict) -> str:
    """The URL a weapon lives at, percent-encoded — `url_slug` is its file."""
    return url_path("/weapons/" + url_slug(spec))


# The app's dark palette (style.css `prefers-color-scheme: dark`), so a card
# pasted into a chat looks like the page it opens.
CARD_BG, CARD_TEXT, CARD_MUTED, CARD_GOLD = "#0e1014", "#f2f4f8", "#a6adbb", "#e8c37a"
# CJK-capable, in preference order; the last entry is the graceful give-up.
CARD_FONTS = ("C:/Windows/Fonts/msyhbd.ttc", "C:/Windows/Fonts/msyh.ttc",
              "C:/Windows/Fonts/simhei.ttf", "/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc",
              "/System/Library/Fonts/STHeiti Medium.ttc",
              "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf")


def card_font(size: int):
    from PIL import ImageFont

    for path in CARD_FONTS:
        if Path(path).exists():
            try:
                return ImageFont.truetype(path, size)
            except OSError:
                pass
    return ImageFont.load_default(size)


# WHAT DRAWING A CARD DEPENDS ON BESIDES ITS ARGUMENTS. Bumped by hand when
# `og_card` changes what it paints: the digest below cannot see the code.
CARD_SIG = "card-v1"


def og_card(out: Path, name: str, cn: str | None, facts: str, stats: str) -> bool:
    """Draw the link-preview image for one weapon — OUR art, not DE's.

    The site now ships the weapon renders too (`ship_art`), so this is no
    longer about what we may host. It is about what a card has to SAY: a
    preview in a chat window is read in one glance, and a render on a
    transparent background says only "a gun". The card names the weapon in
    both languages, states the numbers the reader came for, and carries our
    wordmark — and being ours, no policy question touches it.
    """
    try:
        from PIL import Image, ImageDraw
    except ImportError:
        return False
    img = Image.new("RGB", (1200, 630), CARD_BG)
    d = ImageDraw.Draw(img)
    d.rectangle([0, 0, 1200, 6], fill=CARD_GOLD)
    mark = card_font(34)
    d.text((72, 64), "WF", font=mark, fill=CARD_TEXT)
    d.text((72 + d.textlength("WF", font=mark), 64), "Sim", font=mark, fill=CARD_GOLD)

    y = 190
    d.text((72, y), name, font=card_font(76), fill=CARD_TEXT)
    y += 96
    if cn:
        d.text((72, y), cn, font=card_font(40), fill=CARD_GOLD)
        y += 62
    d.text((72, y), facts, font=card_font(28), fill=CARD_MUTED)
    y += 52
    # The stat line is long; wrap it rather than let it run off the card.
    line, words, f = "", stats.split(" "), card_font(26)
    for w in words:
        probe = f"{line} {w}".strip()
        if d.textlength(probe, font=f) > 1056:
            d.text((72, y), line, font=f, fill=CARD_TEXT)
            y, line = y + 38, w
        else:
            line = probe
    if line:
        d.text((72, y), line, font=f, fill=CARD_TEXT)
    d.text((72, 548), "wfsim.app · builder · simulator · optimizer",
           font=card_font(26), fill=CARD_MUTED)
    out.parent.mkdir(parents=True, exist_ok=True)
    # DRAWN ONCE PER SET OF INPUTS. `img.save(..., optimize=True)` is 36 ms and
    # there are 387 of them — FOURTEEN SECONDS of a build, spent redrawing
    # pictures whose every input was what it was last time. The card is a pure
    # function of the arguments above plus the code that paints it, so a digest
    # of those answers "would this come out identical" exactly.
    #
    # THE CODE IS IN THE DIGEST TOO, as `CARD_SIG`: a card redrawn only when its
    # text moves is a card that never picks up a new layout.
    key = hashlib.sha256(
        "\x00".join([CARD_SIG, name, cn or "", facts, stats]).encode("utf-8")
    ).hexdigest()[:16]
    # THE SIGNATURE LIVES UNDER `target/`, not beside the card. `site/` is
    # committed, and 387 sidecar files nobody reads is noise in every diff; a
    # fresh clone has no signatures and redraws, which is the safe direction.
    sig = ROOT / "target" / "og-sigs" / (out.stem + ".sig")
    sig.parent.mkdir(parents=True, exist_ok=True)
    if out.exists() and sig.exists() and sig.read_text(encoding="utf-8").strip() == key:
        return True
    past_the_scanner(lambda: img.save(out, "PNG", optimize=True))
    sig.write_text(key, encoding="utf-8")
    return True


# WHAT THE EDGE IS TOLD ABOUT EACH PATH. Cloudflare's default for a static
# asset is `max-age=0, must-revalidate`, which buys a round trip per file per
# session — on the 2.11 MB/s the desktop updater measured to Shanghai, a picker
# opening forty icons pays forty of them before it can draw.
#
# ART ONLY, AND DELIBERATELY. `app.js`, `style.css` and the wasm are served
# under names that carry no content hash, so a reader holding a cached app.js
# beside a fresh wasm is one long `max-age` away — and that pair fails at
# runtime, far from anything that names the cache. Art is addressed by DE's own
# asset name, which changes when the picture does; a week bounds the case where
# it does not.
EDGE_HEADERS = """\
/img/*
  Cache-Control: public, max-age=604800
/og/*
  Cache-Control: public, max-age=604800
/pol/*
  Cache-Control: public, max-age=604800
/partners/*
  Cache-Control: public, max-age=604800
/logo.svg
  Cache-Control: public, max-age=604800
/nona.svg
  Cache-Control: public, max-age=604800
/pkg/*
  Cache-Control: public, max-age=31536000, immutable
/ocr/*
  Cache-Control: public, max-age=31536000, immutable
/lib/*
  Cache-Control: public, max-age=31536000, immutable
/asset/*
  Cache-Control: public, max-age=31536000, immutable
/board/*
  Cache-Control: public, max-age=0, must-revalidate
  Access-Control-Allow-Origin: *
/board.meta.json
  Cache-Control: public, max-age=0, must-revalidate
  Access-Control-Allow-Origin: *
"""

# TWO TIERS, AND THE PAGE IS THE ONLY MUTABLE ONE.
#
# Everything a release serves except the HTML carries a digest of its own bytes
# (`pkg/` and `asset/`), so a cache may keep it for ever: a different build
# cannot ask for the same name. The page keeps its name, names the current
# digests, and is the one file a browser has to ask about — so a repeat visit
# costs ONE conditional request and nothing else touches the network.
#
# THE PAGE'S OWN RULE IS NOT WRITTEN HERE, and that is the one gap in the model.
# Cloudflare's asset layer serves HTML with a short-lived default, which is what
# the whole scheme leans on: a page cached for a week would name digests this
# release no longer serves. `check_release_identity` asserts the shape that
# depends on it — every asset the page names is immutable — so if the default
# ever changes, what fails is a check rather than a reader's browser.
#
# `board/` is a different plane and revalidates for its own reason: it is
# rescored once an hour. `Access-Control-Allow-Origin` is what lets a shell
# serving its own origin fall back to the site for it — see `fetchJson`.
#
# A REVALIDATION OF `board/<weapon>.json` COSTS ONE ROUND TRIP AND A FEW KB, and
# the cross-weapon view reads `board/index.json` at 37 KB on the wire — where
# the whole board was 249 KB and 4.8 MB to parse, on every page load.

# Legacy URLs from the /app/-era layout, plus the one weapon page that shipped
# with an extension.
EDGE_REDIRECTS = """\
/app / 301
/app/ / 301
/app/* /:splat 301
/weapons/Dual_Toxocyst.html /weapons/Dual_Toxocyst 301
"""


# WHAT THE LAST BUILD WROTE, remembered beside the files themselves. It is the
# only way to tell one generation from another on disk: a digest says what a
# file IS, never when it arrived, and an mtime is a claim about when rather than
# an answer about which.
GENERATION = "generation.json"


def keep_one_generation(out: Path, wrote: list[str]) -> None:
    """Delete everything under `out` except this build's files and the LAST
    build's.

    A DEPLOY IS NOT ATOMIC AT THE CLIENT. The page and the files it names ship
    together, but they are CACHED apart — an edge holding the previous page
    hands a reader names this build has already deleted, and the SPA fallback
    answers a deleted `/asset/app.<old>.js` with index.html and a 200. The
    browser runs that HTML as JavaScript, the app never boots, and every surface
    on it is simply gone. Keeping the previous generation is what carries those
    readers across; their next revalidation moves them on.

    ONE GENERATION AND NOT MORE. Two builds of slack is a stale module nothing
    references for a week; one is the width of a deploy.
    """
    # NO MANIFEST MEANS THE FIRST BUILD UNDER THIS RULE, and what is on disk is
    # exactly what the last build left — so it is the previous generation and it
    # is kept. Starting from an empty set instead would delete it, which is the
    # tear this exists to prevent, happening once on the way to preventing it.
    manifest = out / GENERATION
    previous = [f.name for f in out.iterdir()]
    if manifest.exists():
        previous = json.loads(manifest.read_text(encoding="utf-8")).get("names", [])
    keep = {*wrote, *previous, GENERATION}
    for old in out.iterdir():
        if old.name not in keep:
            shutil.rmtree(old) if old.is_dir() else old.unlink()
    manifest.write_text(json.dumps({"names": sorted(wrote)}, indent=1) + "\n",
                        encoding="utf-8", newline="\n")


def ship_wasm_pkg(packs_dir: Path) -> dict:
    """Publish `site/pkg/` under CONTENT-ADDRESSED names, and say what they are.

    THE MODULE IS THE ONE FILE A BROWSER COULD PAIR WRONG. `checkBuildMatches`
    catches an old page against a new script, but `worker.js` fetched the wasm
    from a fixed path with no cache rule — so a reader could hold a cached
    module against a fresh `app.js` and get answers from the previous engine,
    with nothing on either side able to see it. A name carrying the digest
    cannot be served from a cache filled by a different build.

ONE PREVIOUS GENERATION IS KEPT — `keep_one_generation` says why. A stale
    module is 5 MB nothing references, which is worth one build of slack and not
    two.
    """
    digest = hashlib.sha256((WASM_PKG / "wfsim_wasm_bg.wasm").read_bytes()).hexdigest()[:12]
    out = APP / "pkg"
    out.mkdir(parents=True, exist_ok=True)
    names = {"glue": f"wfsim_wasm.{digest}.js", "wasm": f"wfsim_wasm_bg.{digest}.wasm"}
    shutil.copy2(WASM_PKG / "wfsim_wasm.js", out / names["glue"])
    shutil.copy2(WASM_PKG / "wfsim_wasm_bg.wasm", out / names["wasm"])
    names["packs"] = ship_data_packs(packs_dir, out)
    # THE ANSWERS THE BUILD ALREADY KNOWS, asked of this very module and packs
    # (scripts/engine_views.mjs): the page reads its catalog from them.
    p = subprocess.run(["node", str(ROOT / "scripts" / "engine_views.mjs"), str(out),
                        str(out / names["glue"]), str(out / names["wasm"]), *(str(out / n) for n in names["packs"])],
                       cwd=ROOT, stdout=subprocess.PIPE, text=True, encoding="utf-8")
    if p.returncode:
        sys.exit("engine views: the module would not answer, see above")
    names["views"] = json.loads(p.stdout)
    keep_one_generation(out, [names["glue"], names["wasm"], *names["packs"], *names["views"].values()])
    names["digest"] = digest
    return names


def page_packs(pkg: dict) -> list[str]:
    """The packs a PAGE installs: `data` alone, since the catalogs that read the
    other two are the build's files (webapi `packs_needed`) — and none while
    the module still carries its data (`data_packs.apart`)."""
    return [n for n in pkg["packs"] if n.startswith("pack.data.")] if data_packs.apart() else []


# THE OFFICIAL DATA PACK'S FORMAT, the one `engine/build.rs` `PACK_FORMAT` writes.
DATA_FORMAT = 1


def data_id(pkg: dict) -> str:
    """The official data pack's version: the digest its name carries."""
    return next(n for n in pkg["packs"] if n.startswith("pack.data.")).split(".")[2]


def ship_data_packs(packs_dir: Path, out: Path) -> list[str]:
    """THE MODULE'S DATA, beside it under content-addressed names: a data edit
    is a new pack and the module keeps its name (docs/WASM.md §"Code and data").

    `engine_id` reads the same files through `lean_yaml` without building
    anything, so the `data` pack is held to it here, file for file: a file the
    two disagree on would be computed from but not counted, or the reverse."""
    data = json.loads(data_packs.packs(packs_dir)["data"])
    if data.get("format") != DATA_FORMAT:
        sys.exit(f"data pack: format {data.get('format')}, DATA_FORMAT is {DATA_FORMAT}")
    data = data["files"]
    ours = {p.relative_to(ROOT / "data").as_posix(): lean_yaml(p.read_text(encoding="utf-8"))
            for p in sorted((ROOT / "data").rglob("*.yaml")) if is_engine_data(p.relative_to(ROOT).as_posix())}
    if set(data) != set(ours):
        sys.exit(f"data pack: engine_id and build.rs disagree on which files are data: {sorted(set(data) ^ set(ours))[:10]}")
    differ = [p for p in data if data[p] != ours[p]]
    if differ:
        sys.exit(f"data pack: lean_yaml and build.rs strip these differently: {differ[:10]}")
    # THE DAY THE ENGINE STOPS CARRYING ITS DATA is the clients' contract too.
    said = data_packs.APART_FROM.strftime("%Y-%m-%d %H:%M UTC")
    if said not in (ROOT / "docs" / "CLIENTS.md").read_text(encoding="utf-8"):
        sys.exit(f"docs/CLIENTS.md does not say the engine is apart from {said} (data_packs.APART_FROM)")
    return data_packs.publish(packs_dir, out, hashed=True)


def ship_mcp_engine(pkg: dict) -> None:
    """`mcp/engine.js`: the engine this build publishes, as the MCP worker
    imports it — the page's own glue made a module, and the wasm by its path in
    `site/pkg/`, so the worker bundles the one binary the site serves rather
    than a second copy. A worker cannot compile wasm from bytes at run time; an
    imported module is compiled when the worker is uploaded. Its data packs are
    imported beside it, and installed before the first call."""
    glue = (APP / "pkg" / pkg["glue"]).read_text(encoding="utf-8")
    # MCP needs `data` and `site`, never `pack.text` (whose full UI + card text
    # grows per locale); cross-locale name lookup reads the lean `i18n.names` view.
    # The Node bot server still reads `BOT_TEXT_PACK` by path (not an ES import,
    # so Wrangler never bundles `pack.text` into the MCP worker).
    mcp_packs = [n for n in pkg["packs"] if not n.startswith("pack.text.")]
    text_pack = next((n for n in pkg["packs"] if n.startswith("pack.text.")), None)
    packs = "".join(f'import pack{i} from "../site/pkg/{n}";\n' for i, n in enumerate(mcp_packs))
    names_view = pkg["views"]["/api/i18n/names"]
    bot_text_line = f'export const BOT_TEXT_PACK = "../site/pkg/{text_pack}";\n' if text_pack else ""
    put(ROOT / "mcp" / "engine.js",
        f"// GENERATED by scripts/build_site_app.py from site/pkg/{pkg['glue']} — never edit.\n"
        f'import module from "../site/pkg/{pkg["wasm"]}";\n'
        f'import I18N_NAMES from "../site/pkg/{names_view}";\n'
        f"{packs}"
        f"{glue}\n"
        f'export const ENGINE_DIGEST = "{pkg["digest"]}";\n'
        f"export const ENGINE_PACKS = [{', '.join(f'pack{i}' for i in range(len(mcp_packs)))}];\n"
        f"{bot_text_line}"
        "export { wasm_bindgen, module, I18N_NAMES };\n")


ASSET_DIR = "asset"

# THE ROUTES WHOSE BODY IS NOT IN EVERY DOCUMENT, path -> the `<main>` that is
# theirs. The shell holds one per route and the app shows one of them, so every
# url shipped all four — six thousand characters of somebody else's text on
# four hundred urls, which is four hundred near-copies of one document to
# anything that reads them. Each document keeps the one it IS about; the rest
# travel in a file of their own that the app fetches when a reader asks for one.
DEFERRED_PAGES = {
    "/download": "download-page",
    "/support": "support-page",
    "/benchmark": "bench-page",
}
PAGE_BODIES: dict[str, str] = {}
# …and the route headings that travel inside them, DERIVED rather than
# listed: a second list is a place to forget one.
DEFERRED_H1: set[str] = set()


def take_page_bodies(html: str) -> str:
    """Lift each deferred route's body out of the shell, leaving it empty.

    DEPTH-COUNTED rather than matched with a regex: `<main>` nests inside this
    document, and the first `</main>` after an opening tag is not its own.
    """
    for wanted in DEFERRED_PAGES.values():
        m = re.search(rf'<main id="{wanted}"[^>]*>', html)
        if not m:
            sys.exit(f"index.html: <main id=\"{wanted}\"> is gone — a route would ship no body")
        depth, i = 0, m.start()
        for t in re.finditer(r"</?main\b", html[i:]):
            depth += 1 if t.group(0) == "<main" else -1
            if depth == 0:
                inner = html[i + m.end() - m.start():i + t.start()]
                PAGE_BODIES[wanted] = inner
                DEFERRED_H1.update(re.findall(r'<h1 id="([^"]+)"', inner))
                html = html[:i + m.end() - m.start()] + html[i + t.start():]
                break
        else:
            sys.exit(f"index.html: <main id=\"{wanted}\"> is never closed")
    return html


def put_page_body(html: str, url: str) -> str:
    """Put one route's own body back, for the document that IS that route."""
    wanted = DEFERRED_PAGES.get(url[len(SITE):] or "/")
    if not wanted:
        return html
    m = re.search(rf'(<main id="{wanted}"[^>]*>)', html)
    if not m:
        sys.exit(f"shell: <main id=\"{wanted}\"> is gone — {url} would ship no body")
    return html[:m.end()] + PAGE_BODIES[wanted] + html[m.end():]


def publish_hashed(html: str) -> str:
    """Give `app.js`, `style.css` and `worker.js` CONTENT-ADDRESSED names, and
    return the page pointing at them.

    THE PAGE IS THE ONLY MUTABLE FILE A RELEASE HAS. Everything it names carries
    a digest of its own bytes, so a cache may keep those for ever — a different
    build cannot ask for the same name. What that buys is the REPEAT VISIT: one
    conditional request for the page and nothing else on the network, where three
    files that keep their names cost three blocking round trips before a cached
    page may draw.

    IN DEPENDENCY ORDER, LEAVES FIRST. `worker.js` names the hashed wasm,
    `app.js` names the hashed worker, and the page names the hashed `app.js` —
    so each is hashed only once everything it mentions is final. Hashing before
    a substitution is the failure this order exists to prevent, and it is a
    quiet one: the bytes served stop being the bytes the name was computed
    from, and a cache holds that for a year.

    THE UNHASHED COPIES ARE REMOVED, not left beside them. Nothing references
    one, and a file the page never asks for is payload every client downloads.

    THE PREVIOUS GENERATION STAYS, which is not the same thing: those files ARE
    referenced, by every cached page that has not revalidated yet.
    `keep_one_generation` says what that buys.
    """
    out = APP / ASSET_DIR
    out.mkdir(parents=True, exist_ok=True)
    wrote: list[str] = []

    def place(src: Path, stem: str, ext: str) -> str:
        body = src.read_bytes()
        name = f"{stem}.{hashlib.sha256(body).hexdigest()[:12]}{ext}"
        (out / name).write_bytes(body)
        wrote.append(name)
        src.unlink()
        return f"/{ASSET_DIR}/{name}"

    worker_url = place(APP / "worker.js", "worker", ".js")

    # THE DEFERRED BODIES, hashed before `app.js` for the reason every leaf is:
    # the page names the script and the script names this, so this is final
    # first. One file rather than four — a reader who opens one of these pages
    # is a click away from the others, and four requests to save nine kilobytes
    # is a worse trade than one.
    html = take_page_bodies(html)
    # JSON AND NOT `.html`, because the edge serves HTML as PAGES: an asset
    # named `.html` is redirected to its extensionless twin (`html_handling`
    # in wrangler.jsonc), so the app fetched a 307 and four pages drew empty
    # on the deployed site while every local check passed.
    (APP / "pages.json").write_text(json.dumps(PAGE_BODIES, ensure_ascii=False),
                                    encoding="utf-8", newline=chr(10))
    pages_url = place(APP / "pages.json", "pages", ".json")
    dictionary = "warframe-dictionary.json"
    shutil.copyfile(STATIC / dictionary, APP / dictionary)
    dictionary_url = place(APP / dictionary, "warframe-dictionary", ".json")
    drops = "warframe-drops.json"
    shutil.copyfile(STATIC / drops, APP / drops)
    drops_url = place(APP / drops, "warframe-drops", ".json")

    app_src = (APP / "app.js").read_text(encoding="utf-8")
    wired = app_src.replace('new Worker("/worker.js")', f'new Worker("{worker_url}")')
    if wired == app_src:
        sys.exit('app.js: new Worker("/worker.js") not found — the worker would 404')
    voiced = wired.replace('PAGE_BODIES_URL = "/pages.json"', f'PAGE_BODIES_URL = "{pages_url}"')
    if voiced == wired:
        sys.exit('app.js: PAGE_BODIES_URL not found — four pages would draw empty')
    with_dictionary = voiced.replace('DICTIONARY_URL = "/warframe-dictionary.json"',
                                     f'DICTIONARY_URL = "{dictionary_url}"')
    if with_dictionary == voiced:
        sys.exit("app.js: DICTIONARY_URL not found")
    with_drops = with_dictionary.replace('DROPS_URL = "/warframe-drops.json"',
                                         f'DROPS_URL = "{drops_url}"')
    if with_drops == with_dictionary:
        sys.exit("app.js: DROPS_URL not found")
    (APP / "app.js").write_text(with_drops, encoding="utf-8", newline=chr(10))

    app_url = place(APP / "app.js", "app", ".js")
    css_url = place(APP / "style.css", "style", ".css")
    nona_url = place_nona(out, wrote)

    for was, now in ((quote_attr("/app.js"), quote_attr(app_url)),
                     (quote_attr("/style.css"), quote_attr(css_url)),
                     (quote_attr("/nona/index.js"), quote_attr(nona_url))):
        if was not in html:
            sys.exit(f"index.html: {was} not found — the page would name a file that is gone")
        html = html.replace(was, now)
    keep_one_generation(out, wrote)
    print(f"assets: {app_url}  {css_url}  {worker_url}  {nona_url}")
    return html


def nona_files() -> list[Path]:
    """Every file of Nona's module tree, in a fixed order."""
    return sorted(p for p in (STATIC / "nona").rglob("*") if p.is_file())


def place_nona(out: Path, wrote: list[str]) -> str:
    """NONA'S MODULES AS ONE DIRECTORY, named by a digest over every file in it
    — paths and bytes — so her relative imports keep working and a release that
    changes any one of them is a new directory. docs/NONA.md §Loading."""
    src = STATIC / "nona"
    h = hashlib.sha256()
    for f in nona_files():
        h.update(f.relative_to(src).as_posix().encode("utf-8") + b"\0" + f.read_bytes())
    name = f"nona.{h.hexdigest()[:12]}"
    if (out / name).exists():
        shutil.rmtree(out / name)
    shutil.copytree(src, out / name)
    wrote.append(name)
    return f"/{ASSET_DIR}/{name}/index.js"


def quote_attr(path: str) -> str:
    """One asset path as it appears in the markup, quotes and all — so a
    replacement cannot match a prefix of a longer path."""
    return '"' + path + '"'


# What a number is computed from, for `engine_id`: the code that computes it
# and the data it reads — the `data` pack's files (engine/build.rs `pack_of`),
# which `ship_data_packs` holds this list to. The gas macro sets the weights
# work is priced by, so it is the engine too.
ENGINE_SOURCES = ("engine/src", "webapi/src", "wasm/src", "native/src", "tools/gas-macro", "data")
ENGINE_BUILD_INPUTS = ("Cargo.toml", "Cargo.lock", "scripts/native_pgo.py",
                       "tests/fixtures/simulation-cost.json", "tests/gas/rows.json")
ENGINE_SOURCES_NOT = ("data/i18n/", "data/board_state.yaml", "data/market.yaml",
                      "data/assets.yaml", "data/notes.yaml", "data/concepts.yaml", "data/surveys/")
# …and what the engine carries but no number is computed from: the overlay's
# own code.
ENGINE_ID_NOT = ("engine/src/data/i18n.rs", "webapi/src/i18n.rs", "engine/src/data/concepts.rs")


def is_test_source(rel: str) -> bool:
    return "/tests/" in rel or rel.endswith(("/tests.rs", "_tests.rs"))


def is_engine_data(rel: str) -> bool:
    """A file of the `data` pack: what build.rs embeds is `*.yaml`, less the rest."""
    return rel.startswith("data/") and rel.endswith(".yaml") and not rel.startswith(ENGINE_SOURCES_NOT)


def lean_yaml(text: str) -> str:
    """A data file as the engine reads it: full-line comments and blank lines
    gone, a block scalar's lines kept (engine/build.rs `strip_comments`), so an
    edit to a source note moves no engine."""
    out, block = [], None
    for line in text.replace("\r\n", "\n").split("\n"):
        indent = len(line) - len(line.lstrip())
        if block is not None:
            if not line.strip() or indent > block:
                out.append(line)
                continue
            block = None
        t = line.lstrip()
        if not t or t.startswith("#"):
            continue
        tail = line.rstrip().rstrip("-+").rstrip("0123456789")
        if tail.endswith(("|", ">")):
            block = indent
        out.append(line)
    return "".join(f"{l}\n" for l in out)


PROSE_QUOTED = re.compile(r'"(?:\\.|[^"\\])*"' + r"|'[^']*'")


@functools.cache
def prose_keys() -> tuple:
    """data/prose.yaml: the keys that are text wherever they appear."""
    return tuple(yaml.safe_load((ROOT / "data" / "prose.yaml").read_text(encoding="utf-8"))["keys"])


def without_prose(text: str) -> str:
    """A lean data file less every block-style entry of a prose key, value and
    all (engine/src/prose.rs). Inside a block scalar or a flow collection no
    line is taken for a key, so what this does not understand stays in."""
    key = re.compile(r"^( *)(- )?(" + "|".join(map(re.escape, prose_keys())) + r"):( |$)")
    out, skip, block, flow = [], None, None, 0
    for line in text.split("\n"):
        indent = len(line) - len(line.lstrip(" "))
        if skip is not None:
            if not line.strip() or indent > skip:
                continue
            skip = None
        if block is not None:
            if not line.strip() or indent > block:
                out.append(line)
                continue
            block = None
        m = key.match(line) if not flow else None
        if m:
            skip = len(m.group(1)) + (2 if m.group(2) else 0)
            if m.group(2):
                out.append(m.group(1) + "-")
            continue
        out.append(line)
        bare = PROSE_QUOTED.sub("", line)
        flow = max(0, flow + bare.count("[") + bare.count("{") - bare.count("]") - bare.count("}"))
        if not flow and bare.rstrip().rstrip("-+0123456789").endswith(("|", ">")):
            block = indent
    return "\n".join(out)


def engine_files() -> dict:
    """What `engine_id` reads, as the grace compares it: each weapon and kitgun
    part file by its own digest, and every other file but a test as one, `rest`.
    Data is read lean (`lean_yaml`) and less its prose (`without_prose`); Rust as
    its tokens (`rust_tokens`)."""
    out, rest = {}, hashlib.sha256()
    files = sorted(p for d in ENGINE_SOURCES for p in (ROOT / d).rglob("*") if p.is_file())
    code, tests = {}, []
    for p in files:
        rel = p.relative_to(ROOT).as_posix()
        if rel.endswith(".rs"):
            code[rel], mods = rust_tokens.digest_text(p.read_text(encoding="utf-8"))
            tests += rust_tokens.test_module_paths(rel, mods)
    for p in files + [ROOT / name for name in ENGINE_BUILD_INPUTS]:
        rel = p.relative_to(ROOT).as_posix()
        if (is_test_source(rel) or rel.startswith(ENGINE_ID_NOT) or rel in tests or rel.startswith(tuple(tests))
                or (rel.startswith("data/") and not is_engine_data(rel))):
            continue
        body = code[rel].encode("utf-8") if rel in code else p.read_bytes().replace(bytes([13, 10]), bytes([10]))
        if rel.startswith("data/"):
            body = without_prose(lean_yaml(body.decode("utf-8"))).encode("utf-8")
        if rel.startswith(("data/weapons/", "data/kitguns/", "data/zaws/")) and rel.endswith(".yaml"):
            out[rel] = hashlib.sha256(body).hexdigest()[:12]
        else:
            rest.update(rel.encode("utf-8") + bytes(1) + body + bytes(1))
    out["rest"] = rest.hexdigest()[:16]
    return out


# AN OLDER ENGINE STILL ACCEPTED (worker/verify.js `graceOf`): a client built on
# one keeps computing the board for `ENGINE_GRACE_DAYS` after the engine that
# replaced it. Each served engine leaves its file list in `site/engines/`. When
# what moved since is weapon data and tests, it is accepted as the served engine
# on every weapon but the ones touched or linked to them by `inherits`, a
# transform group or a riven family; when anything else moved, on every row, its
# answers only joining the served engine's (`join`, worker/tasks.js `decide`).
ENGINE_GRACE_DAYS = 3
ENGINES_DIR = APP / "engines"


def changed_weapons(paths) -> set | None:
    """The weapons whose rows `paths` may move, or None when they may move any.
    A kitgun chamber's file is the weapon naming it as its `kitgun`; any other
    kitgun part, every kitgun."""
    specs = [yload(p.read_text(encoding="utf-8")) for p in (ROOT / "data" / "weapons").rglob("*.yaml")]
    specs = [s for s in specs if isinstance(s, dict) and s.get("id")]
    ids = set()
    for rel in paths:
        if not rel.endswith(".yaml"):
            return None
        if rel.startswith("data/kitguns/chambers/"):
            ids |= {s["id"] for s in specs if s.get("kitgun") == Path(rel).stem}
        elif rel.startswith("data/kitguns/"):
            ids |= {s["id"] for s in specs if s.get("kitgun")}
        elif rel.startswith("data/zaws/"):
            ids |= {s["id"] for s in specs if s.get("zaw")}
        elif rel.startswith("data/weapons/"):
            p = ROOT / rel
            spec = yload(p.read_text(encoding="utf-8")) if p.is_file() else None
            ids.add(spec["id"] if isinstance(spec, dict) and spec.get("id") else Path(rel).stem)
        else:
            return None
    # LINKED WEAPONS MOVE TOGETHER: a form and what it inherits, and all that
    # share a transform group or a riven family, walked until nothing is added.
    near = {}
    for spec in specs:
        for node in ([("w", spec["inherits"])] if spec.get("inherits") else []) +                 [(k, spec[f]) for k, f in (("t", "transform_group"), ("r", "riven_family")) if spec.get(f)]:
            near.setdefault(("w", spec["id"]), set()).add(node)
            near.setdefault(node, set()).add(("w", spec["id"]))
    seen, todo = set(), [("w", i) for i in ids]
    while todo:
        n = todo.pop()
        if n not in seen:
            seen.add(n)
            todo.extend(near.get(n, ()))
    ids = {v for k, v in seen if k == "w"}
    return ids


def accepted_engines(current: str) -> list:
    """This engine's file list kept, and every older one still accepted."""
    now = time.time()
    stamp = lambda t: time.strftime("%Y-%m-%dT%H:%M:%S.000Z", time.gmtime(t))
    ENGINES_DIR.mkdir(parents=True, exist_ok=True)
    mine = ENGINES_DIR / f"{current}.json"
    files = engine_files()
    served_from = json.loads(mine.read_text(encoding="utf-8"))["served_from"] if mine.is_file() else stamp(now)
    mine.write_text(json.dumps({"engine": current, "served_from": served_from, "files": files},
                               separators=(",", ":"), sort_keys=True), encoding="utf-8", newline=chr(10))
    kept = sorted((json.loads(p.read_text(encoding="utf-8")) for p in ENGINES_DIR.glob("*.json")),
                  key=lambda m: m["served_from"])
    out = []
    for i, m in enumerate(kept):
        if m["engine"] == current:
            continue
        after = next((n for n in kept[i + 1:]), None)
        retired = calendar.timegm(time.strptime(after["served_from"][:19], "%Y-%m-%dT%H:%M:%S")) if after else now
        until = retired + ENGINE_GRACE_DAYS * 86400
        if until <= now:
            (ENGINES_DIR / f"{m['engine']}.json").unlink()
            continue
        moved = {p for p in set(m["files"]) | set(files) if m["files"].get(p) != files.get(p)}
        weapons = changed_weapons(moved)
        # ITS CODE MOVED, so no row is known to keep its bits: it is accepted on
        # every row, its answers only joining the served engine's (`join`).
        out.append({"engine": m["engine"], "until": stamp(until), "join": True} if weapons is None
                   else {"engine": m["engine"], "until": stamp(until), "changed": sorted(weapons)})
    return out


def protocols_served() -> tuple[int, list[int]]:
    """THE PROTOCOLS, read from worker/verify.js — the one place they are set.
    `PROTOCOL` and `PACK_PROTOCOL` are numbers; `PROTOCOLS_SERVED` a Set of them
    or of those names. A shape this cannot read fails the build."""
    src = (ROOT / "worker" / "verify.js").read_text(encoding="utf-8")
    consts = {m.group(1): int(m.group(2)) for m in re.finditer(r"^export const (PROTOCOL|PACK_PROTOCOL) = (\d+);", src, re.M)}
    m = re.search(r"^export const PROTOCOLS_SERVED = new Set\(\[([^\]]*)\]\);", src, re.M)
    if "PROTOCOL" not in consts or not m:
        sys.exit("build_site_app: worker/verify.js no longer states PROTOCOL / PROTOCOLS_SERVED as this reads them")
    served = [consts[x.strip()] if x.strip() in consts else int(x.strip()) for x in m.group(1).split(",")]
    return consts["PROTOCOL"], served


def engine_id() -> str:
    """WHICH ENGINE — what a result records, so two results say whether they
    were computed by the same arithmetic on the same data (docs/UI.md
    §Results). The wasm module's own digest moves with every translation it
    carries, which would call every result "older engine" after a wording
    change. It is `engine_files`, so a test or a data file's source note moves
    nothing; a comment in the code still does, erring towards "not comparable".
    """
    h = hashlib.sha256()
    for rel, digest in sorted(engine_files().items()):
        h.update(rel.encode("utf-8") + bytes(1) + digest.encode("ascii") + bytes(1))
    return h.hexdigest()[:12]


# THE DESKTOP CLIENT'S NATIVE ENGINE: what the client adds to `site/`
# (`desktop/payload/`, read by `desktop/build.rs` and `payload_manifest.py`).
NATIVE_OUT = ROOT / "desktop" / "payload" / "native"
NATIVE_TARGET = "x86_64-pc-windows-msvc"
NATIVE_DLL = ROOT / "target" / NATIVE_TARGET / "release" / "wfsim_native.dll"


def ship_native_engine(pkg: dict) -> None:
    """`desktop/payload/native/`: the engine as a library under a content-hashed
    name, its `data` pack beside it, and `engine.json` naming both, the engine
    id, their SHA-256s and the rows the page proves it on against the wasm
    before using it (`82-desktop.js`). The shell installs the pack before the
    first call (desktop/src/native.rs).

    BUILT ONLY WHERE IT CAN BE — on Windows, or elsewhere through `cargo xwin`
    (the ship workflow's Linux runner) — and only when the engine id moved: the
    library is committed, so an unmoved engine keeps the bytes already staged.
    Neither at hand, a stale one is said, and harmless: the page compares its
    own engine id with the one named here and computes on wasm when they differ.
    """
    want = engine_id()
    named_file = NATIVE_OUT / "engine.json"
    named = json.loads(named_file.read_text(encoding="utf-8")) if named_file.exists() else {}
    canary = json.loads((ROOT / "tests" / "gas" / "rows.json").read_text(encoding="utf-8"))
    apart = data_packs.apart()
    current = (named.get("engine") == want and named.get("canary") == canary and named.get("apart") == apart
               and (NATIVE_OUT / str(named.get("file"))).is_file() and (NATIVE_OUT / str(named.get("data"))).is_file())
    if current:
        print(f"+ native engine {want} unchanged — not rebuilt")
        return
    xwin = sys.platform != "win32"
    if xwin and not shutil.which("cargo-xwin"):
        print(f"!! desktop/payload/native/ is engine {named.get('engine')}, this tree is {want}: "
              "the desktop client computes on wasm until a build on Windows or with cargo-xwin")
        return
    # THE C RUNTIME LINKED IN (`crt-static`): a third party loads this DLL on
    # machines without the VC++ 2015-2022 redistributable, where it would not load.
    print("+ cargo", "xwin build" if xwin else "build", "--release -p wfsim-native --target", NATIVE_TARGET, "(crt-static)")
    subprocess.run(["cargo", *(["xwin", "build"] if xwin else ["build"]), "--release", "-p", "wfsim-native", "--target", NATIVE_TARGET], cwd=ROOT, check=True,
                   env={**data_packs.build_env(), "CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS": "-C target-feature=+crt-static"})
    body = NATIVE_DLL.read_bytes()
    sha = hashlib.sha256(body).hexdigest()
    name = f"wfsim_engine.{sha[:12]}.dll"
    NATIVE_OUT.mkdir(parents=True, exist_ok=True)
    for old in NATIVE_OUT.iterdir():
        old.unlink()
    (NATIVE_OUT / name).write_bytes(body)
    data = next(n for n in pkg["packs"] if n.startswith("pack.data."))
    shutil.copy2(APP / "pkg" / data, NATIVE_OUT / data)
    data_sha = hashlib.sha256((NATIVE_OUT / data).read_bytes()).hexdigest()
    named_file.write_text(json.dumps({"engine": want, "file": name, "sha256": sha, "canary": canary,
                                      "data": data, "data_sha256": data_sha, "apart": apart},
                                     separators=(",", ":"), sort_keys=True) + chr(10),
                          encoding="utf-8", newline=chr(10))
    print(f"+ native engine {want}: {name}, {len(body) / 1e6:.1f} MB")


def release_id() -> str:
    """WHICH RELEASE THIS IS — a digest over the release plane and nothing else.

    docs/DISTRIBUTION.md §Identity. It is what a reader quotes when two clients
    disagree, so it has to move when the CODE moves and stay still otherwise:
    the sources the page is built from, plus the engine module they drive.
    `BUILD_ID` answers a narrower question — page against script — and does not
    cover the wasm, which is exactly where a disagreement about a NUMBER comes
    from.

    Art is not in it. A release with one more weapon picture is the same
    release, and a shell that streams its art instead of shipping it is running
    that same release too.
    """
    h = hashlib.sha256()
    h.update((STATIC / "index.html").read_bytes())
    h.update(app_source().encode("utf-8"))
    for name in ("style.css", "worker.js", "page_cache.js", "warframe-dictionary.json", "warframe-drops.json"):
        h.update((STATIC / name).read_bytes())
    for f in nona_files():
        h.update(f.read_bytes())
    for name in ("wfsim_wasm.js", "wfsim_wasm_bg.wasm"):
        h.update((WASM_PKG / name).read_bytes())
    return h.hexdigest()[:12]


def ship_edge_config() -> None:
    """Write `site/_headers` and `site/_redirects`, the two files the Workers
    asset layer reads (`wrangler.jsonc`).

    GENERATED RATHER THAN COMMITTED BY HAND. `site/` is this script's output and
    a hand-placed file inside it survives only because nothing here clears the
    directory — which makes it invisible to anyone reading the build to find out
    what gets deployed, and silently absent from a build into a fresh directory.
    """
    (APP / "_headers").write_text(EDGE_HEADERS, encoding="utf-8", newline="\n")
    (APP / "_redirects").write_text(EDGE_REDIRECTS, encoding="utf-8", newline="\n")


# WHAT THE PAGE IS SENT, AND WHY IT IS NOT WHAT WAS DOWNLOADED.
#
# `ART_MAX` is the largest size the CSS ever draws this art (`.wcard .wc-img`,
# 84px) doubled for a 2x display. Above that the pixels cannot be seen. If a
# surface ever draws art larger, raise this — a stale cap is a blurry page.
#
# WEBP, AND LOSSY. Measured over the cache: the downloads are already tight
# (448 of 855 are palettized PNG), so re-encoding at full size wins 1.2x and
# downscaling to PNG LOSES — resampling turns flat fills into gradients that
# PNG cannot pack. Only the pair wins: 27.2 KiB -> ~8 KiB, 3x. Lossless webp at
# this size is a wash, which is what makes q80 the choice and not the default.
ART_MAX = 168
ART_QUALITY = 80
ART_SIG = "art-v1"
# THE DERIVED ART, by what it was derived from. ci.yml's `site` job keeps it
# between runs (`.github/actions/site-tools`).
ART_KEPT = ROOT / "target" / "art"


def derive_art(src: Path, dst: Path) -> str:
    """Downscale one cached image into the form the page asks for, and return
    the key it is kept under.

    DERIVED HERE AND NOT IN THE CACHE. `web/cache/img/` holds what the CDN and
    the wiki served, byte for byte — it is the record of what was fetched, and
    the native server answers `.webp` out of it directly (`img_response`). This
    is a DEPLOYMENT step, so it belongs to the thing that builds the deployment.
    """
    from PIL import Image

    # KEYED BY THE BYTES IN, never by an mtime: a fresh checkout or a restored
    # cache stamps every file anew, and an mtime key re-encoded all of them on
    # every CI run, nine minutes of a thirteen-minute build.
    key = hashlib.sha256(
        f"{ART_SIG}\x00{ART_MAX}\x00{ART_QUALITY}\x00".encode("utf-8") + src.read_bytes()
    ).hexdigest()[:24]
    kept = ART_KEPT / f"{key}.webp"
    if kept.exists():
        if not dst.exists() or dst.read_bytes() != kept.read_bytes():
            past_the_scanner(lambda: shutil.copyfile(kept, dst))
        return key
    img = Image.open(src)
    img.load()
    # RGBA THROUGHOUT: 448 of these are palettized and 66 already carry alpha,
    # and webp cannot take a P-mode image. Converting a palette that holds
    # transparency straight to RGB would fill it black.
    if img.mode != "RGBA":
        img = img.convert("RGBA")
    img.thumbnail((ART_MAX, ART_MAX), Image.LANCZOS)
    # TO A TEMPORARY NAME FIRST, so a run that dies mid-write keeps no half file
    # under a key that says it is whole; a name per thread, as two names can
    # hold one picture.
    part = kept.with_name(f"{key}.{threading.get_ident()}.part")
    past_the_scanner(lambda: img.save(part, "WEBP", quality=ART_QUALITY, method=6))
    part.replace(kept)
    past_the_scanner(lambda: shutil.copyfile(kept, dst))
    return key


def checked_pins(kind: str, part: str) -> list[dict]:
    """Refuse missing, corrupt or unreferenced pinned build inputs."""
    cache = ROOT / "web" / "cache" / kind
    pins = json.loads((ROOT / "web" / kind / "pins.json").read_text(encoding="utf-8"))["files"]
    bad = [p["name"] for p in pins if not (cache / p["name"]).exists()
           or hashlib.sha256((cache / p["name"]).read_bytes()).hexdigest() != p["sha256"]]
    if bad:
        sys.exit(f"{len(bad)} {kind} files are not the pinned bytes ({', '.join(bad)}) — "
                 "run `python scripts/fetch_ocr.py`")
    # THE PAGE ASKS FOR EACH PIN BY NAME, so a renamed pin is a 404 nobody sees
    # until a reader needs it.
    page = (ROOT / "web" / "src" / "static" / "app" / part).read_text(encoding="utf-8")
    unasked = [p["name"] for p in pins if p["name"] not in page]
    if unasked:
        sys.exit(f"{part} does not ask for {', '.join(unasked)} — web/{kind}/pins.json and the page disagree")
    return pins


def ship_pinned(kind: str, part: str) -> None:
    """Derive same-origin pinned files; regenerate fully so retired pins leave."""
    pins = checked_pins(kind, part)
    cache = ROOT / "web" / "cache" / kind
    out = APP / kind
    shutil.rmtree(out, ignore_errors=True)
    out.mkdir(parents=True)
    for p in pins:
        shutil.copy2(cache / p["name"], out / p["name"])
    shutil.copy2(ROOT / "web" / kind / "LICENSES.txt", out / "LICENSES.txt")


def checked_art() -> set[str]:
    """Derive `site/img/` from the art cache, so the static deployment serves
    game art from ITS OWN ORIGIN.

    A third-party image host is unreliable-to-blocked from mainland China,
    which is where the players are — so the app's own images would be the
    slowest, least reliable thing on the page for its actual audience.
    Same-origin removes the question entirely: if wfsim.app loads, its art
    loads.

    The art is Digital Extremes' and this repository makes no grant in it —
    `LICENSE-DATA.md` §4. No Warframe or Digital Extremes logo is used, so the
    only mark on this site is our own. Shipping the renders costs ~4.5 MB
    write-once, against a 2 MB wasm this script rewrites on every build.
    """
    cache = ROOT / "web" / "cache" / "img"
    assets = yload((ROOT / "data" / "assets.yaml").read_text(encoding="utf-8"))
    # `wiki:` says where the BUILD fetches it from; the cached file is bare.
    want = {
        v[5:] if str(v).startswith("wiki:") else v
        for table in assets.values() if isinstance(table, dict)
        for v in table.values()
    }
    # Art a data file declares itself, because the CDN does not carry it:
    # evolution icons (`icon:`) and enemy portraits (`image:`), both from the
    # wiki. Same rule as everything else — it ships, or the build fails.
    want |= {
        spec[field]
        for rel, field in (("evolutions", "icon"), ("enemies", "image"), ("warframe_abilities", "icon"))
        for f in (ROOT / "data" / rel).rglob("*.yaml")
        for spec in [yload(f.read_text(encoding="utf-8"))]
        if spec.get(field)
    }
    # EXISTS is not the question — IS AN IMAGE is. `Special:FilePath` answers a
    # name that does not exist with 200 and an HTML error page, so a mistyped
    # `icon:` cached as a 31 KB ".png", passed this gate, and shipped a picture
    # no browser could draw (Boar Prime's Incarnon form, 2026-08-03). A gate
    # that only ever says yes is not a gate.
    missing = sorted(n for n in want if not (cache / n).exists())
    corrupt = sorted(n for n in want if (cache / n).exists() and not is_image(cache / n))
    if missing or corrupt:
        bad = missing + corrupt
        sys.exit(
            f"{len(bad)} images are not usable "
            f"({', '.join(bad[:4])}{' …' if len(bad) > 4 else ''}) — "
            f"{len(missing)} not cached, {len(corrupt)} cached but not an image; "
            "run `python scripts/fetch_images.py`"
        )
    return want


def ship_art() -> None:
    """Derive same-origin art from the same inputs the preflight validates."""
    want = checked_art()
    cache = ROOT / "web" / "cache" / "img"
    out = APP / "img"
    out.mkdir(parents=True, exist_ok=True)
    # APPENDED, NOT SUBSTITUTED. Six stems in this cache carry both extensions
    # for DIFFERENT pictures — `Sobek.png` is the shotgun, `Sobek.jpg` is
    # Shattering Justice — so `<stem>.webp` would silently draw one of each
    # pair on the other's card. `<name>.webp` also makes the reverse exact:
    # the native server strips the suffix and has the cached name back.
    ART_KEPT.mkdir(parents=True, exist_ok=True)
    shipped = [out / (name + ".webp") for name in sorted(want)]
    # PARALLEL: Pillow lets go of the GIL while it encodes, so a cold cache
    # takes a core per image rather than one for all of them.
    with concurrent.futures.ThreadPoolExecutor(os.cpu_count()) as pool:
        keys = set(pool.map(derive_art, [cache / name for name in sorted(want)], shipped))
    # What no image derives from any more leaves the kept set, so it stays the
    # size of one build's art.
    for old in ART_KEPT.iterdir():
        if old.stem not in keys:
            old.unlink()
    # A RENAMED ASSET LEAVES A GHOST otherwise: nothing here clears `site/img/`,
    # so the file the last build shipped stays, gets committed, and is deployed
    # for as long as nobody looks. The art directory is generated in full.
    keep = {p.name for p in shipped}
    for stale in out.iterdir():
        if stale.name not in keep:
            stale.unlink()
    size = sum(p.stat().st_size for p in shipped)
    raw = sum((cache / n).stat().st_size for n in want)
    print(f"art: {len(want)} images -> site/img/ "
          f"({size / 1e6:.1f} MB, from {raw / 1e6:.1f} MB)")


# THE SITE BUILD DOES NOT WRITE A SINGLE BOARD ROW, and that is the rule rather
# than an accident of what is convenient here.
#
# A SECOND WRITER OF PUBLISHED NUMBERS HAS TO REPRODUCE THE FIRST exactly — its
# rounding, its field set, its key order, its float spelling — and each time this
# one failed to, a local build either churned the file or silently dropped a
# field (`valence`, then `riven`) on the way to the page. The rows have one
# writer, `wfsim-board --project`, and one source, the facts.
#
# WHAT IS LEFT IS THE ROSTER'S SHAPE, which the scorer cannot know: it is driven
# by what was submitted, so a weapon nobody has submitted for reaches it in no
# form at all.
#
# EVERY WEAPON IN THE ROSTER GETS A FILE, INCLUDING THE EMPTY ONES. A 404 and an
# empty list are the same thing to `fetch` and opposite things to the page: a
# weapon nobody has submitted is the INVITATION, and it is the one whose standing
# the projection most wants to state. Without a file it would read as a board
# that failed to load and say nothing at all.
def guard_board_files() -> None:
    """`site/board/` holds one file per roster weapon, plus the index."""
    per = APP / "board"
    per.mkdir(parents=True, exist_ok=True)
    ids = {spec["id"] for spec in roster()}
    made = []
    for wid in sorted(ids):
        f = per / f"{wid}.json"
        if not f.exists():
            f.write_text("[]", encoding="utf-8")
            made.append(wid)
    # …AND NOTHING ELSE. A weapon dropped from the roster otherwise leaves a file
    # the page would go on serving rows from, and which the publisher would carry
    # forward for ever because a carry reads the directory rather than the roster.
    # `index.json` is the publisher's own derived file and is not a weapon.
    gone = []
    for f in sorted(per.glob("*.json")):
        if f.stem != "index" and f.stem not in ids:
            f.unlink()
            gone.append(f.stem)
    rows = 0
    for f in per.glob("*.json"):
        if f.stem != "index":
            rows += f.read_text(encoding="utf-8").count('"benchmark"')
    print(f"board: {len(ids)} weapon file(s), {rows} rows"
          + (f", added {made}" if made else "")
          + (f", removed {gone}" if gone else ""))


# Every heading in `index.html` that is a ROUTE'S OWN, by its id. One HTML file
# answers every route, so all five ship in every page and exactly one of them is
# the heading of the page being served. `w-name` is the weapon route's, empty in
# the shell and filled by `app.js` on boot.
ROUTE_H1 = ("h-home", "h-download", "h-benchmark", "h-utility", "h-support", "w-name", "wf-name", "comp-name", "op-name", "slot-name", "ent-name")


def one_h1(page: str, keep: str | None, text: str | None = None) -> str:
    """Demote every route heading except this route's, so a page has ONE <h1>.

    A PAGE SAYS WHAT IT IS ABOUT ONCE. One HTML file answers every route, so
    without this each of the 389 pages carries all five headings and a crawler
    reads 389 near-identical pages that each claim to be about the Windows
    client. Styling is by class (`.hero-h`, `.home-h`), never by tag, so a
    demoted heading looks the same.

    `text` FILLS THE KEPT ONE, which is what lets the weapon page have a single
    heading rather than a crawler's copy beside an empty placeholder: `app.js`
    assigns `#w-name` on boot, so writing the name in here is the same string
    arriving earlier, for the reader who runs no JavaScript.
    """
    for hid in ROUTE_H1:
        was = page
        if hid == keep:
            if text is None:
                continue
            page = re.sub(rf'(<h1 id="{hid}"[^>]*>).*?(</h1>)',
                          lambda m: m.group(1) + html_mod.escape(text) + m.group(2),
                          page, count=1, flags=re.S)
        else:
            page = re.sub(rf'<h1 (id="{hid}"[^>]*)>(.*?)</h1>',
                          r"<h2 \1>\2</h2>", page, count=1, flags=re.S)
        if page == was:
            # A HEADING THAT IS NOT HERE IS NOT A FAILURE WHEN ITS PAGE IS NOT
            # HERE EITHER: a deferred body takes its own <h1> with it, which is
            # this function's goal reached earlier and not a shell that lost
            # one. Any other absence still stops the build.
            if hid in DEFERRED_H1 and hid != keep:
                continue
            sys.exit(f"index.html: <h1 id=\"{hid}\"> not found — heading not set")
    return page


@functools.lru_cache(maxsize=1)
def gear_names() -> dict:
    """`id` -> display name, for everything a board row can name."""
    out = {}
    for rel in ("mods", "arcanes"):
        for f in (ROOT / "data" / rel).rglob("*.yaml"):
            spec = yload(f.read_text(encoding="utf-8"))
            if isinstance(spec, dict) and spec.get("id") and spec.get("name"):
                out[spec["id"]] = spec["name"]
    return out


@functools.lru_cache(maxsize=1)
def board_asof() -> str:
    """The publication date of the bundled board snapshot."""
    meta = APP / "board.meta.json"
    scored_at = json.loads(meta.read_text(encoding="utf-8")).get("scored_at") if meta.exists() else None
    return datetime.fromtimestamp(scored_at, timezone.utc).date().isoformat() if scored_at else ""


def board_catalog_url(weapon: str) -> str:
    return f"{BOARD_CATALOG}?weapon={quote(weapon, safe='')}"


@functools.lru_cache(maxsize=1)
def ladder_cells() -> list:
    """`(cell id, base id, [rung])` for every cell off a ruler's base — the ids
    `engine::board::benchmarks::expand_ladder` makes: one rung per laddered
    axis, the base cell (every first rung) left out, `__<tag>` per other rung.
    A SECOND READING OF THAT RULE, for a build that runs no engine: change one,
    change both."""
    import itertools
    axes = {f.stem: yload(f.read_text(encoding="utf-8"))
            for f in (ROOT / "data" / "benchmarks" / "axes").glob("*.yaml")}
    out = []
    for f in sorted((ROOT / "data" / "benchmarks").glob("*.yaml")):
        spec = yload(f.read_text(encoding="utf-8"))
        ladder = spec.get("ladder") or []
        for combo in itertools.product(*(axes[a]["values"] for a in ladder)):
            off = [r for a, r in zip(ladder, combo) if r is not axes[a]["values"][0]]
            if off:
                out.append((spec["id"] + "".join(f"__{r['tag']}" for r in off), spec["id"], off))
    return out


@functools.lru_cache(maxsize=1)
def base_rulers() -> dict:
    """ruler id -> (reading order, name, standard), one per ruler file. A FILE IS
    ITS LADDER'S BASE CELL, whose name fills each `{axis}` hole with the axis's
    first rung (`expand_ladder`); the order is the one the roster sorts on
    (`board::benchmarks::all`), so every list arrives as the page lists them."""
    axes = {f.stem: yload(f.read_text(encoding="utf-8"))
            for f in (ROOT / "data" / "benchmarks" / "axes").glob("*.yaml")}
    out = {}
    for f in sorted((ROOT / "data" / "benchmarks").glob("*.yaml")):
        spec = yload(f.read_text(encoding="utf-8"))
        name = re.sub(r"\{([a-z_]+)\}", lambda m: axes[m.group(1)]["values"][0]["short"], spec["name"])
        order = (not spec.get("primary"), not spec["id"].startswith("standard_"), "single" not in spec["id"], spec["id"])
        out[spec["id"]] = (order, name, str(spec.get("standard") or ""))
    return dict(sorted(out.items(), key=lambda kv: kv[1][0]))


@functools.lru_cache(maxsize=1)
def board_best() -> dict:
    """weapon id -> [(ruler name, row)], the best RIVEN-FREE row under each.
    READ ONCE A BUILD: every weapon page asks, and each read is all of
    `site/board/` — twelve hundred of them were most of a build's time.

    THE NUMBER TRAVELS WITH ITS FIGHT. A score is meaningless without the
    scenario that produced it, and a benchmark's `name` already states that
    scenario in full — enemy, level, count, duration and metric — so a row
    quoted with its ruler's name cannot be flattened into "this weapon does N".
    That is the whole reason it is worth publishing to a reader who will never
    run the fight, machine or human.

    RIVEN-FREE, because a riven is a roll nobody else has. The top row overall
    is frequently one, and a build the reader cannot reproduce is a worse answer
    to "what should I put on this" than the best one they can.

    `site/board/` is the bundled archive. The published catalog supplies the
    current board independently of the website build.
    """
    # A cell's rows are skipped below like any id this table does not hold.
    rulers = {k: (*order, name) for k, (order, name, _) in base_rulers().items()}
    files = [f for f in sorted((APP / "board").glob("*.json")) if f.stem != "index"]
    if not files:
        sys.exit("board_best: site/board/ holds no weapon file — wrong source")
    seen = 0
    out: dict = {}
    for f in files:
        best: dict = {}
        for row in json.loads(f.read_text(encoding="utf-8")):
            seen += 1
            if row.get("riven") or "riven" in (row.get("mods") or ()):
                continue
            ruler = rulers.get(row.get("benchmark"))
            # A ROW UNDER A RETIRED RULER IS SKIPPED, not published under its
            # id: the file may hold rows this roster no longer defines, and a
            # sentence naming a ruler the reader cannot look up states nothing.
            if ruler is None:
                continue
            score = row.get("score")
            if score is None:
                continue
            if score > best.get(row["benchmark"], (float("-inf"),))[0]:
                best[row["benchmark"]] = (score, ruler, row)
        if best:
            out[f.stem] = [(ruler[4], row) for _, ruler, row
                           in sorted(best.values(), key=lambda b: b[1][:4])]
    # …AND THE SECOND GUARD: rows exist and not one of them reached a page, so
    # the ruler ids in the files and in `data/benchmarks/` have come apart.
    if seen and not out:
        sys.exit(f"board_best: {seen} published rows and not one sentence — "
                 "the ruler ids in site/board/ are not the roster's")
    print(f"board: {len(out)} weapon(s) carry a board sentence")
    return out


def unmodelled_reasons() -> dict:
    """The shared admissions by id — `data/unmodelled/reasons.yaml`."""
    y = yload((ROOT / "data" / "unmodelled" / "reasons.yaml").read_text(encoding="utf-8"))
    return {k: (v or {}).get("text", "") for k, v in (y.get("reasons") or {}).items()}


def caveats_of(spec: dict, reasons: dict) -> list[str]:
    """WHAT THIS WEAPON'S NUMBER DOES NOT ACCOUNT FOR, in the weapon's own words.

    A reference carries its parameters and the reason carries the template, so
    the sentence is assembled the way the app assembles it — one spelling of
    each admission, not one per weapon (`data/unmodelled/reasons.yaml`).
    """
    out = []
    for item in spec.get("unmodeled") or ():
        if isinstance(item, str):
            out.append(item)
            continue
        text = reasons.get((item or {}).get("reason"), "")
        if not text:
            continue
        for k, v in (item or {}).items():
            if k == "reason":
                continue
            shown = f"{v:g}" if isinstance(v, (int, float)) and not isinstance(v, bool) else str(v)
            text = text.replace("{" + k + "}", shown)
        out.append(text)
    return out


def measured_record(row) -> str:
    """When and by which version a row was measured — `2026-10-06 00:52 UTC ·
    4f892ee6e4` — or "" where the row says neither. UTC because a static page
    has no reader's clock; the app redraws it in theirs."""
    at = row.get("measured_at") or ""
    at = at.replace("T", " ").replace("Z", " UTC") if at else ""
    return " · ".join(x for x in (at.strip(), row.get("measured_by") or "") if x)



# Edge-localized SEO routes (`/<lang>/...` served by `worker/pages.js`).
SEO_LOCALES = (
    ("zh", "zh-Hans", "zh-Hans"),
    ("tc", "zh-Hant", "zh-Hant"),
    ("ja", "ja", "ja"),
    ("ko", "ko", "ko"),
    ("pt", "pt-BR", "pt"),
    ("es", "es", "es"),
    ("ru", "ru", "ru"),
)

SEO_TEMPLATES = {
    "zh": {
        "html_lang": "zh-Hans",
        "hreflang": "zh-Hans",
        "home_title": "WFSim — 星际战甲配装器、模拟器与优化器",
        "home_desc": "每一击都算数。对照真实敌人模拟星际战甲配装——对比实战 KPM 与 DPS，自动寻优每套方案，数据经游戏内实测校准。",
        "weapon_title": "{name} 实战配装与 DPS 模拟 | WFSim",
        "weapon_desc": "{name} 实战模拟配装，不看纸面 DPS。对比高分 KPM 与 DPS 方案，寻优每一格配置，实测校准。",
        "weapon_modules": {
            "builder": "{name} 配装编辑器与面板结算 | WFSim",
            "simulator": "{name} 实战战斗模拟与 DPS 测试 | WFSim",
            "optimizer": "{name} 自动寻优配装器 | WFSim",
            "rivens": "{name} 裂罅紫卡收益模拟 | WFSim",
            "riven-analyst": "{name} 裂罅紫卡词条分析与洗卡收益 | WFSim",
        },
        "warframe_title": "{name} 战甲配装与属性结算 | WFSim",
        "warframe_desc": "{name} 战甲配装与属性技能实时结算，在 WFSim 中配置并验证完整战甲方案。",
        "companion_title": "{name} 同伴配装与属性结算 | WFSim",
        "companion_desc": "{name} 同伴配装、属性结算与适配武器配置。",
        "mod_title": "{name} Mod 属性、引擎规则与榜单采用率 | WFSim",
        "mod_desc": "{name} 逐级数值、WFSim 引擎规则、互斥关系、榜单采用率与官方掉落来源。",
        "arcane_title": "{name} 赋能效果、引擎规则与榜单采用率 | WFSim",
        "arcane_desc": "{name} 逐级赋能效果、WFSim 引擎规则、榜单采用率与官方掉落来源。",
        "pages": {
            "/weapons": ["全部 {n} 把星际战甲武器配装与模拟 | WFSim", "浏览 WFSim 收录的全部星际战甲武器，实测校准模拟实战 KPM 与 DPS 并自动寻优配装。"],
            "/mods": ["星际战甲 Mod 权威图鉴与引擎规则 | WFSim", "浏览 WFSim 收录的全部武器、战甲、光环、同伴与指挥官 Mod 的逐级数值、引擎规则与榜单采用率。"],
            "/arcanes": ["星际战甲赋能权威图鉴与引擎规则 | WFSim", "浏览 WFSim 收录的全部武器、战甲与指挥官赋能的逐级效果、引擎规则与榜单采用率。"],
            "/benchmark": ["星际战甲武器基准排行榜 | WFSim", "同一战斗标尺下的全武器强度排行：每把星际战甲武器的实战模拟 KPM 与 DPS 成绩。"],
            "/operator": ["指挥官专精学派配置 | WFSim", "配置战甲关联的指挥官专精学派与生效节点，联动武器与战甲战斗模拟。"],
            "/utility/fissures": ["虚空裂缝实时监控 | WFSim", "实时查看当前开放的所有星际战甲虚空裂缝、钢铁之路与虚空风暴，支持筛选与提醒。"],
            "/utility/arbitrations": ["仲裁任务实时与未来 14 天排班 | WFSim", "查看当前及未来两周每小时的星际战甲仲裁任务、节点与派系，支持偏好筛选与提醒。"],
            "/utility/dictionary": ["星际战甲 15 语言官方词典 | WFSim", "跨 15 种语言查询 Warframe 官方译名，或粘贴聊天记录自动识别其中物品与术语。"],
            "/utility/drops": ["星际战甲官方掉落表与遗物查询 | WFSim", "查询任意 Mod、遗物（核桃）、资源、赋能与蓝图的官方掉落来源、精炼概率、入库状态与当前虚空裂缝。"],
            "/download": ["下载 WFSim 桌面端（Windows / Mac / Linux） | WFSim", "下载 WFSim 桌面应用，与网页版同源引擎，离线可用、本地算力更快。"],
            "/support": ["支持 WFSim · 计算原理与说明 | WFSim", "了解 WFSim 的计算原理、实测校准方法与开源许可说明。"],
            "/compute": ["社区协同计算 | WFSim", "志愿者设备共同计算 WFSim 的公开排行榜与裂罅收益，全部结果对所有玩家免费开放。"],
            "/contributors": ["社区贡献者 | WFSim", "致谢参与 WFSim 协同计算与实测校准的社区志愿者。"],
            "/community/projects": ["社区生态项目 | WFSim", "探索围绕 WFSim 构建的独立社区工具与开源项目。"],
        },
    },
    "tc": {
        "html_lang": "zh-Hant",
        "hreflang": "zh-Hant",
        "home_title": "WFSim — Warframe 配裝器、模擬器與最佳化器",
        "home_desc": "每一擊都算數。對照真實敵人模擬 Warframe 配裝——比較實戰 KPM 與 DPS，自動最佳化每套方案，數據經遊戲內實測校準。",
        "weapon_title": "{name} 實戰配裝與 DPS 模擬 | WFSim",
        "weapon_desc": "{name} 實戰模擬配裝，不看紙面 DPS。比較高分 KPM 與 DPS 方案，最佳化每一格配置，實測校準。",
        "weapon_modules": {
            "builder": "{name} 配裝編輯器與面板結算 | WFSim",
            "simulator": "{name} 實戰戰鬥模擬與 DPS 測試 | WFSim",
            "optimizer": "{name} 自動尋優配裝器 | WFSim",
            "rivens": "{name} 裂罅紫卡收益模擬 | WFSim",
            "riven-analyst": "{name} 裂罅紫卡詞條分析與洗卡收益 | WFSim",
        },
        "warframe_title": "{name} 戰甲配裝與屬性結算 | WFSim",
        "warframe_desc": "{name} 戰甲配裝與屬性技能即時結算，在 WFSim 中配置並驗證完整戰甲方案。",
        "companion_title": "{name} 同伴配裝與屬性結算 | WFSim",
        "companion_desc": "{name} 同伴配裝、屬性結算與相容武器配置。",
        "mod_title": "{name} Mod 屬性、引擎規則與榜單採用率 | WFSim",
        "mod_desc": "{name} 逐級數值、WFSim 引擎規則、互斥關係、榜單採用率與官方掉落來源。",
        "arcane_title": "{name} 賦能效果、引擎規則與榜單採用率 | WFSim",
        "arcane_desc": "{name} 逐級賦能效果、WFSim 引擎規則、榜單採用率與官方掉落來源。",
        "pages": {
            "/weapons": ["全部 {n} 把 Warframe 武器配裝與模擬 | WFSim", "瀏覽 WFSim 收錄的全部 Warframe 武器，實測校準模擬實戰 KPM 與 DPS 並自動最佳化配裝。"],
            "/mods": ["Warframe Mod 權威圖鑑與引擎規則 | WFSim", "瀏覽 WFSim 收錄的全部武器、戰甲、光環、同伴與指揮官 Mod 的逐級數值、引擎規則與榜單採用率。"],
            "/arcanes": ["Warframe 賦能權威圖鑑與引擎規則 | WFSim", "瀏覽 WFSim 收錄的全部武器、戰甲與指揮官賦能的逐級效果、引擎規則與榜單採用率。"],
            "/benchmark": ["Warframe 武器基準排行榜 | WFSim", "同一戰鬥標尺下的全武器強度排行，每筆成績皆由 WFSim 引擎計算。"],
            "/operator": ["指揮官專精學派配置 | WFSim", "配置戰甲連結的指揮官專精學派與節點，連動戰鬥模擬。"],
            "/utility/fissures": ["虛空裂縫即時監控 | WFSim", "即時查看當前開放的 Warframe 虛空裂縫、鋼鐵之路與虛空風暴。"],
            "/utility/arbitrations": ["仲裁任務即時與未來 14 天排程 | WFSim", "查看當前與未來兩週每小時的 Warframe 仲裁任務、節點與派系。"],
            "/utility/dictionary": ["Warframe 15 語言官方譯名詞典 | WFSim", "跨 15 種語言查詢 Warframe 官方名稱，或貼上聊天內容自動辨識物品。"],
            "/utility/drops": ["Warframe 官方掉落表與遺物查詢 | WFSim", "查詢任意 Mod、遺物、資源、賦能與藍圖的官方掉落來源、精煉機率、入庫狀態與當前虛空裂縫。"],
            "/download": ["下載 WFSim 桌面版（Windows / Mac / Linux） | WFSim", "下載 WFSim 桌面應用程式，離線可用且運算更快。"],
            "/support": ["支持 WFSim · 計算原理與說明 | WFSim", "了解 WFSim 計算原理、實測校準方式與開源授權。"],
            "/compute": ["社群協同運算 | WFSim", "志工裝置共同運算 WFSim 公開排行榜與裂罅分析，永久免費開放。"],
            "/contributors": ["社群貢獻者 | WFSim", "感謝參與 WFSim 協同運算與實測校準的社群志工。"],
            "/community/projects": ["社群專案 | WFSim", "探索圍繞 WFSim 打造的獨立社群工具與開源專案。"],
        },
    },
    "ja": {
        "html_lang": "ja",
        "hreflang": "ja",
        "home_title": "WFSim — Warframe ビルド作成・シミュレーター・最適化",
        "home_desc": "一撃一撃を、正確に。実戦の敵で Warframe ビルドをシミュレーション——実測準拠の KPM・DPS を比較し、構成を最適化。",
        "weapon_title": "{name} 実戦ビルド・DPS シミュレーター | WFSim",
        "weapon_desc": "{name} の実戦シミュレーションビルド。机上 DPS ではなく実戦の KPM・DPS を比較し、全スロットを実測準拠で最適化。",
        "weapon_modules": {
            "builder": "{name} ビルド構成＆ステータス計算 | WFSim",
            "simulator": "{name} 実戦戦闘＆DPS シミュレーター | WFSim",
            "optimizer": "{name} ビルド自動最適化 | WFSim",
            "rivens": "{name} Riven シミュレーター | WFSim",
            "riven-analyst": "{name} Riven 性能分析＆ロール評価 | WFSim",
        },
        "warframe_title": "{name} Warframe ビルド＆ステータス計算 | WFSim",
        "warframe_desc": "{name} の Warframe ビルドとアビリティ・ステータスを正確に計算。完全な構成を WFSim で検証。",
        "companion_title": "{name} コンパニオンビルド＆ステータス計算 | WFSim",
        "companion_desc": "{name} のコンパニオンビルド、ステータス計算と対応武器構成。",
        "mod_title": "{name} Mod ステータス・仕様・採用率 | WFSim",
        "mod_desc": "{name} のランク別数値、WFSim エンジン仕様、互換性、ランキング採用率と公式ドロップ情報。",
        "arcane_title": "{name} アルケイン効果・仕様・採用率 | WFSim",
        "arcane_desc": "{name} のランク別効果、WFSim エンジン仕様、ランキング採用率と公式ドロップ情報。",
        "pages": {
            "/weapons": ["全 {n} 種の Warframe 武器ビルド＆シミュレーション | WFSim", "WFSim が対応する全 Warframe 武器の実戦シミュレーションとビルド最適化一覧。"],
            "/mods": ["Warframe Mod データベース＆仕様一覧 | WFSim", "WFSim の全武器・Warframe・オーラ・コンパニオン Mod の数値、エンジン仕様と採用率。"],
            "/arcanes": ["Warframe アルケイン データベース＆仕様一覧 | WFSim", "WFSim の全武器・Warframe・オペレーター アルケインの数値、仕様と採用率。"],
            "/benchmark": ["Warframe 武器ベンチマークランキング | WFSim", "同一基準で全 Warframe 武器の実戦ビルドを比較する実測準拠ランキング。"],
            "/operator": ["オペレーター＆フォーカス道ビルド | WFSim", "Warframe ビルドに連携するフォーカス道とノードを設定。"],
            "/utility/fissures": ["Void 亀裂リアルタイム情報 | WFSim", "現在開催中の Warframe Void 亀裂・鋼の道のり・Void 嵐をリアルタイム表示。"],
            "/utility/arbitrations": ["仲裁ミッション予定表（今後 14 日間） | WFSim", "現在および今後 14 日間の Warframe 仲裁ミッション・ノード・勢力スケジュール。"],
            "/utility/dictionary": ["Warframe 15 言語公式用語辞典 | WFSim", "15 言語の Warframe 公式アイテム名を横断検索。"],
            "/utility/drops": ["Warframe 公式ドロップテーブル・レリック検索 | WFSim", "Mod・レリック・素材・アルケイン・設計図の公式ドロップ確率、格納状態、開催中の Void 亀裂を検索。"],
            "/download": ["WFSim デスクトップ版ダウンロード（Windows / Mac / Linux） | WFSim", "オフライン動作・高速計算対応の WFSim デスクトップアプリ。"],
            "/support": ["WFSim を支援・計算仕様について | WFSim", "WFSim の計算仕様、実測検証とオープンソースライセンスについて。"],
            "/compute": ["コミュニティ分散計算 | WFSim", "ボランティアの計算力でランキングと Riven 解析を支える無料プロジェクト。"],
            "/contributors": ["貢献者一覧 | WFSim", "WFSim の分散計算と検証に貢献するコミュニティメンバー。"],
            "/community/projects": ["コミュニティプロジェクト | WFSim", "WFSim を活用した独立系コミュニティツール一覧。"],
        },
    },
    "ko": {
        "html_lang": "ko",
        "hreflang": "ko",
        "home_title": "WFSim — 워프레임 빌더 · 시뮬레이터 · 최적화",
        "home_desc": "모든 일격이 계산된다. 실제 적을 상대로 워프레임 빌드를 시뮬레이션하고, 인게임 실측 기준으로 KPM·DPS 비교 및 최적화를 실행합니다.",
        "weapon_title": "{name} 실전 모딩 · DPS 시뮬레이터 | WFSim",
        "weapon_desc": "{name} 실전 전투 시뮬레이션 모딩. 단순 표기 DPS가 아닌 실제 KPM·DPS를 비교하고 모든 슬롯을 실측 기준으로 최적화합니다.",
        "weapon_modules": {
            "builder": "{name} 모딩 빌더 및 스탯 계산 | WFSim",
            "simulator": "{name} 실전 전투 및 DPS 시뮬레이터 | WFSim",
            "optimizer": "{name} 자동 빌드 최적화 | WFSim",
            "rivens": "{name} 리벤 시뮬레이터 | WFSim",
            "riven-analyst": "{name} 리벤 옵션 분석기 | WFSim",
        },
        "warframe_title": "{name} 워프레임 빌드 및 스탯 계산 | WFSim",
        "warframe_desc": "{name} 워프레임 빌드와 어빌리티·스탯을 정확히 계산하고 WFSim에서 완성된 구성을 검증합니다.",
        "companion_title": "{name} 동반자 빌드 및 스탯 계산 | WFSim",
        "companion_desc": "{name} 동반자 빌드, 스탯 계산 및 호환 무기 구성.",
        "mod_title": "{name} 모드 수치 · 엔진 규칙 · 채택률 | WFSim",
        "mod_desc": "{name} 랭크별 수치, WFSim 엔진 규칙, 호환성, 랭킹 채택률 및 공식 드롭 정보.",
        "arcane_title": "{name} 아케인 효과 · 엔진 규칙 · 채택률 | WFSim",
        "arcane_desc": "{name} 랭크별 효과, WFSim 엔진 규칙, 랭킹 채택률 및 공식 드롭 정보.",
        "pages": {
            "/weapons": ["전체 {n}종 워프레임 무기 빌드 및 시뮬레이션 | WFSim", "WFSim에서 지원하는 모든 워프레임 무기의 실전 시뮬레이션 및 빌드 최적화 목록."],
            "/mods": ["워프레임 모드 데이터베이스 및 엔진 규칙 | WFSim", "WFSim에 수록된 전체 무기·워프레임·오라·동반자 모드의 수치, 규칙 및 채택률."],
            "/arcanes": ["워프레임 아케인 데이터베이스 및 엔진 규칙 | WFSim", "WFSim에 수록된 전체 무기·워프레임·오퍼레이터 아케인의 효과, 규칙 및 채택률."],
            "/benchmark": ["워프레임 무기 벤치마크 랭킹 | WFSim", "동일한 전투 기준으로 측정한 모든 워프레임 무기의 최고 빌드 순위."],
            "/operator": ["오퍼레이터 및 포커스 유파 설정 | WFSim", "워프레임 빌드와 연동되는 포커스 유파 및 노드 구성."],
            "/utility/fissures": ["실시간 보이드 균열 현황 | WFSim", "현재 열려 있는 모든 워프레임 보이드 균열, 강철의 길, 보이드 폭풍 실시간 확인."],
            "/utility/arbitrations": ["중재 미션 실시간 및 14일 일정표 | WFSim", "현재 및 향후 2주간 워프레임 중재 미션, 노드, 팩션 일정과 알림."],
            "/utility/dictionary": ["워프레임 15개 언어 공식 용어 사전 | WFSim", "15개 언어의 공식 워프레임 아이템 이름을 한 번에 검색하세요."],
            "/utility/drops": ["워프레임 공식 드롭 테이블 · 성유물 검색 | WFSim", "모드, 성유물, 자원, 아케인, 설계도의 공식 드롭 확률, 단종 여부 및 현재 보이드 균열을 검색하세요."],
            "/download": ["WFSim 데스크톱 다운로드 (Windows / Mac / Linux) | WFSim", "오프라인 실행 및 더 빠른 연산을 지원하는 WFSim 데스크톱 앱."],
            "/support": ["WFSim 후원 및 소개 | WFSim", "WFSim의 계산 방식, 인게임 실측 검증 및 오픈소스 안내."],
            "/compute": ["커뮤니티 분산 연산 | WFSim", "자원봉사자 기기로 무료 랭킹과 리벤 분석을 함께 계산합니다."],
            "/contributors": ["기여자 목록 | WFSim", "WFSim 분산 연산과 검증에 참여하는 커뮤니티 기여자."],
            "/community/projects": ["커뮤니티 프로젝트 | WFSim", "WFSim을 기반으로 만들어진 커뮤니티 도구를 만나보세요."],
        },
    },
    "pt": {
        "html_lang": "pt-BR",
        "hreflang": "pt",
        "home_title": "WFSim — Construtor, Simulador e Otimizador de Warframe",
        "home_desc": "Cada golpe conta. Simule builds de Warframe contra inimigos reais — compare KPM e DPS reais e otimize equipamentos, calibrado no jogo.",
        "weapon_title": "{name} — Builds Simulados e DPS (Warframe) | WFSim",
        "weapon_desc": "Builds de {name} simulados contra inimigos reais — não DPS de papel. Compare KPM e DPS reais e otimize cada slot, calibrado no jogo.",
        "weapon_modules": {
            "builder": "{name} — Editor de Build e Status (Warframe) | WFSim",
            "simulator": "{name} — Simulador de Combate e DPS | WFSim",
            "optimizer": "{name} — Otimizador Automático de Build | WFSim",
            "rivens": "{name} — Simulador de Riven | WFSim",
            "riven-analyst": "{name} — Analisador de Riven e Rolls | WFSim",
        },
        "warframe_title": "{name} — Build de Warframe e Status | WFSim",
        "warframe_desc": "Builds de {name} com status e habilidades resolvidos. Monte e teste configurações completas de Warframe no WFSim.",
        "companion_title": "{name} — Build de Companheiro e Status | WFSim",
        "companion_desc": "Builds do companheiro {name} com status resolvidos e armas compatíveis no WFSim.",
        "mod_title": "{name} — Mod, Regras do Motor e Adoção (Warframe) | WFSim",
        "mod_desc": "Valores por nível de {name}, regras do motor WFSim, compatibilidade, adoção no ranking e drops oficiais.",
        "arcane_title": "{name} — Arcano, Regras do Motor e Adoção (Warframe) | WFSim",
        "arcane_desc": "Efeitos por nível de {name}, regras do motor WFSim, adoção no ranking e drops oficiais.",
        "pages": {
            "/weapons": ["Todas as {n} Armas de Warframe — Builds e Simulação | WFSim", "Explore todas as armas de Warframe modeladas no WFSim com simulação de combate e otimização."],
            "/mods": ["Catálogo de Mods de Warframe e Regras do Motor | WFSim", "Explore todos os Mods modelados no WFSim com valores por nível, regras e adoção no ranking."],
            "/arcanes": ["Catálogo de Arcanos de Warframe e Regras do Motor | WFSim", "Explore todos os Arcanos modelados no WFSim com efeitos por nível, regras e adoção no ranking."],
            "/benchmark": ["Ranking Benchmark de Armas de Warframe | WFSim", "Ranking de todas as armas de Warframe sob o mesmo cenário de combate, calculado pelo WFSim."],
            "/operator": ["Operador e Escolas de Foco (Warframe) | WFSim", "Configure a escola de Foco e nós do Operador vinculados à sua build de Warframe."],
            "/utility/fissures": ["Fendas do Void ao Vivo | WFSim", "Acompanhe todas as Fendas do Void, Percurso de Aço e Tempestades do Void abertas agora no Warframe."],
            "/utility/arbitrations": ["Arbitragens ao Vivo e Agenda de 14 Dias | WFSim", "Veja a Arbitragem atual e as próximas duas semanas de missões no Warframe com alertas."],
            "/utility/dictionary": ["Dicionário Oficial de Warframe (15 Idiomas) | WFSim", "Consulte nomes oficiais de itens do Warframe em 15 idiomas."],
            "/utility/drops": ["Tabela Oficial de Drops e Relíquias (Warframe) | WFSim", "Pesquise onde encontrar qualquer Mod, Relíquia, Recurso, Arcano ou Diagrama com chances oficiais e Fendas do Void ao vivo."],
            "/download": ["Baixar WFSim para Windows, Mac e Linux | WFSim", "Aplicativo desktop do WFSim com execução offline e mais velocidade."],
            "/support": ["Apoie o WFSim — Sobre e Código Aberto | WFSim", "Como o WFSim simula o combate no Warframe e detalhes da licença AGPL-3.0."],
            "/compute": ["Computação Comunitária | WFSim", "Voluntários calculam juntos o ranking público e análises de Riven do WFSim gratuitamente."],
            "/contributors": ["Contribuidores | WFSim", "Voluntários que contribuem com poder de computação e medições para o WFSim."],
            "/community/projects": ["Projetos da Comunidade | WFSim", "Descubra projetos independentes criados em torno do WFSim."],
        },
    },
    "es": {
        "html_lang": "es",
        "hreflang": "es",
        "home_title": "WFSim — Constructor, Simulador y Optimizador de Warframe",
        "home_desc": "Cada golpe cuenta. Simula builds de Warframe contra enemigos reales — compara KPM y DPS reales y optimiza equipamientos, calibrado en el juego.",
        "weapon_title": "{name} — Builds Simulados y DPS (Warframe) | WFSim",
        "weapon_desc": "Builds de {name} simulados contra enemigos reales — no DPS en papel. Compara KPM y DPS reales y optimiza cada ranura, calibrado en el juego.",
        "weapon_modules": {
            "builder": "{name} — Editor de Build y Estadísticas (Warframe) | WFSim",
            "simulator": "{name} — Simulador de Combate y DPS | WFSim",
            "optimizer": "{name} — Optimizador Automático de Build | WFSim",
            "rivens": "{name} — Simulador de Agrietados (Rivens) | WFSim",
            "riven-analyst": "{name} — Analizador de Agrietados (Rivens) | WFSim",
        },
        "warframe_title": "{name} — Build de Warframe y Estadísticas | WFSim",
        "warframe_desc": "Builds de {name} con estadísticas y habilidades resueltas. Configura y prueba equipamientos completos de Warframe en WFSim.",
        "companion_title": "{name} — Build de Compañero y Estadísticas | WFSim",
        "companion_desc": "Builds del compañero {name} con estadísticas resueltas y armas compatibles en WFSim.",
        "mod_title": "{name} — Mod, Reglas del Motor y Adopción (Warframe) | WFSim",
        "mod_desc": "Valores por rango de {name}, reglas del motor WFSim, compatibilidad, adopción en el ranking y drops oficiales.",
        "arcane_title": "{name} — Arcano, Reglas del Motor y Adopción (Warframe) | WFSim",
        "arcane_desc": "Efectos por rango de {name}, reglas del motor WFSim, adopción en el ranking y drops oficiales.",
        "pages": {
            "/weapons": ["Todas las {n} Armas de Warframe — Builds y Simulación | WFSim", "Explora todas las armas de Warframe modeladas en WFSim con simulación de combate y optimización."],
            "/mods": ["Catálogo de Mods de Warframe y Reglas del Motor | WFSim", "Explora todos los Mods modelados en WFSim con valores por rango, reglas y adopción en el ranking."],
            "/arcanes": ["Catálogo de Arcanos de Warframe y Reglas del Motor | WFSim", "Explora todos los Arcanos modelados en WFSim con efectos por rango, reglas y adopción en el ranking."],
            "/benchmark": ["Ranking Benchmark de Armas de Warframe | WFSim", "Ranking de todas las armas de Warframe bajo el mismo escenario de combate, calculado por WFSim."],
            "/operator": ["Operador y Escuelas de Enfoque (Warframe) | WFSim", "Configura la escuela de Enfoque y nodos del Operador vinculados a tu build de Warframe."],
            "/utility/fissures": ["Fisuras del Vacío en Vivo | WFSim", "Consulta todas las Fisuras del Vacío, Camino de Acero y Tormentas del Vacío abiertas ahora en Warframe."],
            "/utility/arbitrations": ["Arbitramentos en Vivo y Horario de 14 Días | WFSim", "Consulta el Arbitramento actual y las próximas dos semanas en Warframe con alertas."],
            "/utility/dictionary": ["Diccionario Oficial de Warframe (15 Idiomas) | WFSim", "Busca nombres oficiales de objetos de Warframe en 15 idiomas."],
            "/utility/drops": ["Tabla Oficial de Drops y Reliquias (Warframe) | WFSim", "Busca dónde cae cualquier Mod, Reliquia, Recurso, Arcano o Plano con probabilidades oficiales y Fisuras del Vacío en vivo."],
            "/download": ["Descargar WFSim para Windows, Mac y Linux | WFSim", "Aplicación de escritorio de WFSim, más rápida y sin conexión."],
            "/support": ["Apoya a WFSim — Acerca de y Código Abierto | WFSim", "Cómo funciona WFSim, calibración en juego y licencia AGPL-3.0."],
            "/compute": ["Cómputo Comunitario | WFSim", "Voluntarios calculan juntos los rankings públicos y análisis de Rivens de WFSim gratis."],
            "/contributors": ["Colaboradores | WFSim", "Voluntarios que aportan cómputo y mediciones a WFSim."],
            "/community/projects": ["Proyectos de la Comunidad | WFSim", "Descubre proyectos independientes creados alrededor de WFSim."],
        },
    },
    "ru": {
        "html_lang": "ru",
        "hreflang": "ru",
        "home_title": "WFSim — Конструктор, симулятор и оптимизатор Warframe",
        "home_desc": "Важен каждый удар. Симулируйте билды Warframe против реальных врагов — сравнивайте KPM и DPS и оптимизируйте сборки с игровой калибровкой.",
        "weapon_title": "{name} — Симулированные билды и DPS (Warframe) | WFSim",
        "weapon_desc": "Билды для {name}, проверенные на реальных врагах — а не бумажный DPS. Сравнивайте KPM и DPS и оптимизируйте каждый слот с игровой калибровкой.",
        "weapon_modules": {
            "builder": "{name} — Конструктор билда и характеристики | WFSim",
            "simulator": "{name} — Симулятор боя и DPS | WFSim",
            "optimizer": "{name} — Автоподбор и оптимизация билда | WFSim",
            "rivens": "{name} — Симулятор модов разлома (МР) | WFSim",
            "riven-analyst": "{name} — Анализ характеристик мода разлома | WFSim",
        },
        "warframe_title": "{name} — Билд варфрейма и характеристики | WFSim",
        "warframe_desc": "Билды {name} с расчётом характеристик и способностей. Собирайте и проверяйте полные конфигурации варфрейма в WFSim.",
        "companion_title": "{name} — Билд компаньона и характеристики | WFSim",
        "companion_desc": "Билды компаньона {name} с расчётом характеристик и совместимым оружием в WFSim.",
        "mod_title": "{name} — Мод, правила движка и популярность (Warframe) | WFSim",
        "mod_desc": "Значения по рангам {name}, правила расчёта WFSim, совместимость, частота в рейтинге и официальный дроп.",
        "arcane_title": "{name} — Мистификатор, правила движка и популярность (Warframe) | WFSim",
        "arcane_desc": "Эффекты по рангам {name}, правила расчёта WFSim, частота в рейтинге и официальный дроп.",
        "pages": {
            "/weapons": ["Всё оружие Warframe ({n}) — билды и симуляция | WFSim", "Полный список оружия Warframe в WFSim с симуляцией боя и оптимизацией билдов."],
            "/mods": ["Каталог модов Warframe и правила движка | WFSim", "Все моды оружия, варфреймов, аур и компаньонов в WFSim с точными правилами и частотой в рейтинге."],
            "/arcanes": ["Каталог мистификаторов Warframe и правила движка | WFSim", "Все мистификаторы оружия, варфреймов и Оператора в WFSim с точными правилами и частотой в рейтинге."],
            "/benchmark": ["Рейтинг оружия Warframe (Бенчмарк) | WFSim", "Сравнение лучших билдов всего оружия Warframe в едином тестовом бою."],
            "/operator": ["Оператор и школы Фокуса (Warframe) | WFSim", "Настройка активной школы Фокуса и узлов Оператора для билда варфрейма."],
            "/utility/fissures": ["Разрывы Бездны онлайн | WFSim", "Актуальный список всех Разрывов Бездны, Стального Пути и Бурь Бездны в Warframe."],
            "/utility/arbitrations": ["Арбитраж онлайн и расписание на 14 дней | WFSim", "Текущий Арбитраж и расписание на две недели вперёд с уведомлениями."],
            "/utility/dictionary": ["Официальный словарь Warframe (15 языков) | WFSim", "Поиск официальных названий предметов Warframe на 15 языках."],
            "/utility/drops": ["Официальная таблица дропа и реликвий (Warframe) | WFSim", "Поиск источников выпадения модов, реликвий, ресурсов, мистификаторов и чертежей с официальными шансами и активными Разрывами Бездны."],
            "/download": ["Скачать WFSim для Windows, Mac и Linux | WFSim", "Десктопное приложение WFSim с офлайн-режимом и ускоренными расчётами."],
            "/support": ["Поддержать WFSim — О проекте | WFSim", "Как работает симуляция WFSim, калибровка по игре и лицензия AGPL-3.0."],
            "/compute": ["Совместные вычисления | WFSim", "Добровольцы вместе рассчитывают публичный рейтинг и анализ МР для всех игроков бесплатно."],
            "/contributors": ["Участники проекта | WFSim", "Добровольцы, помогающие WFSim вычислениями и игровыми замерами."],
            "/community/projects": ["Проекты сообщества | WFSim", "Независимые инструменты и проекты сообщества вокруг WFSim."],
        },
    },
}
SEO_TEMPLATES["cn"] = {**SEO_TEMPLATES["zh"], "html_lang": "zh-Hans-CN", "hreflang": "zh-Hans-CN"}


def hreflang_links(path: str) -> str:
    """Nine-way hreflang cluster (`en`, 7 edge-localized prefixes, `x-default`)."""
    clean = path if path.startswith("/") else "/" + path
    en_url = SITE + ("/" if clean == "/" else clean)
    out = [f'  <link rel="alternate" hreflang="en" href="{en_url}" />']
    for code, _html_lang, hreflang in SEO_LOCALES:
        loc_url = SITE + f"/{code}" + ("" if clean == "/" else clean)
        out.append(f'  <link rel="alternate" hreflang="{hreflang}" href="{loc_url}" />')
    out.append(f'  <link rel="alternate" hreflang="x-default" href="{en_url}" />')
    return "\n".join(out)


def page_ld(name: str, desc: str, url: str, alt_names: list[str] | str | None = None) -> dict:
    """One page's structured data: what it is, where it sits, and all official localized names."""
    ld: dict = {
        "@context": "https://schema.org",
        "@type": "WebPage",
        "name": name,
        "description": desc,
        "url": url,
        "inLanguage": "en",
        "isPartOf": {"@type": "WebApplication", "name": "WFSim", "url": SITE + "/"},
        "breadcrumb": {"@type": "BreadcrumbList", "itemListElement": [
            {"@type": "ListItem", "position": 1, "name": "WFSim", "item": SITE + "/"},
            {"@type": "ListItem", "position": 2, "name": name, "item": url},
        ]},
    }
    if board_asof():
        ld["dateModified"] = board_asof()
    alts = [alt_names] if isinstance(alt_names, str) else list(alt_names or ())
    alts = list(dict.fromkeys(a for a in alts if a and a != name))
    if alts:
        ld["about"] = {
            "@type": "Thing",
            "name": name,
            "alternateName": alts[0] if len(alts) == 1 else alts,
        }
    return ld


def strip_comments(html: str) -> str:
    """One page's markup with the source's comments left behind.

    HALF OF `index.html` IS COMMENT and not one byte of it reaches a reader: a
    crawler does not index a comment and a browser does not render one. The
    shell is written once and served ~400 times, once per prerendered page, so
    it is transfer paid four hundred times for nothing — and again over the
    desktop channel, which is the one surface billed by volume.

    SCRIPT AND STYLE ARE CUT OUT FIRST and put back untouched. `<!--` inside
    them is JavaScript, and a search that runs across one pairs that with a
    `-->` in the markup after it — which either takes live code out or, on the
    safe side of the same bug, leaves the real comment behind.
    """
    keep = [(m.start(), m.end()) for m in
            re.finditer(r"<script\b.*?</script>|<style\b.*?</style>", html, re.S)]
    out, at = [], 0
    for a, b in keep + [(len(html), len(html))]:
        out.append(re.sub(r"<!--.*?-->", "", html[at:a], flags=re.S))
        out.append(html[a:b])
        at = b
    # …AND THE BLANK LINES THEY STOOD ON, which is most of the saving after the
    # comment itself: a block comment owns its own lines and leaves them.
    return re.sub(r"\n[ \t]*(?:\n[ \t]*)+\n", "\n\n", "".join(out))


def shell(flagged: str, title: str, desc: str, url: str, og_img: str, seo: str,
          keep_h1: str | None = None, name: str | None = None,
          alt_names: list[str] | str | None = None) -> str:
    """The app shell carrying ONE page's head and its crawler-visible body.

    Shared by every prerendered page so a new one cannot get half the
    treatment: each page has its own title, OG metadata, hreflang links and
    visible content. The weapon summary remains until current board data
    replaces it.
    """
    flagged = put_page_body(flagged, url)
    page = re.sub(
        r"<title>[^<]*</title>",
        f"<title>{html_mod.escape(title)}</title>",
        flagged,
        count=1,
    )
    page = re.sub(
        r'<meta name="description" content="[^"]*" />',
        f'<meta name="description" content="{html_mod.escape(desc, quote=True)}" />',
        page,
        count=1,
    )
    for prop, value in (
        ("og:title", title),
        ("og:description", desc),
        ("og:url", url),
        ("og:image", og_img),
    ):
        page = re.sub(
            rf'<meta property="{prop}" content="[^"]*" />',
            f'<meta property="{prop}" content="{html_mod.escape(value, quote=True)}" />',
            page,
            count=1,
        )
    rel_path = url[len(SITE):] or "/"
    canoned = re.sub(r'<link rel="canonical" href="[^"]*" />',
                     f'<link rel="canonical" href="{url}" />\n{hreflang_links(rel_path)}',
                     page, count=1)
    if canoned == page:
        sys.exit("index.html: canonical link not found — per-page canonical not set")
    ld = json.dumps(page_ld(name or title, desc, url, alt_names),
                    ensure_ascii=False, separators=(",", ":"))
    lded = re.sub(r'<script type="application/ld\+json">.*?</script>',
                  '<script type="application/ld+json">' + ld + "</script>",
                  canoned, count=1, flags=re.S)
    if lded == canoned:
        sys.exit("index.html: ld+json block not found — per-page structured data not set")
    # The weapon route's heading is the weapon, so it is filled rather than
    # left as the shell's placeholder; every other route spells its own out.
    page = one_h1(lded, keep_h1, name if keep_h1 in ("w-name", "wf-name", "comp-name", "ent-name") else None)
    # A WEAPON PAGE'S ANSWER IS CONTENT, NOT A FALLBACK. It goes into the
    # layout, under the weapon, and nothing removes it — the renderer that
    # decides whether this page is found indexes what it rendered, so a block
    # deleted on boot is a block it never reads. Every other page type already
    # draws its own prose, so for those this stays the fallback it was.
    if keep_h1 == "w-name":
        slot = '<div id="doc" class="doc" hidden></div>'
        if slot not in page:
            sys.exit("index.html: the #doc slot is gone — a weapon page has nowhere to say what it is")
        # STAMPED WITH THE PATH IT WAS WRITTEN FOR. A reader who routes to
        # another weapon without a page load leaves this block describing a
        # page that is no longer open, and the app rewrites it — it tells the
        # two apart by this and by nothing else, so a first load stays exactly
        # what a crawler indexed.
        at = url[len(SITE):] or "/"
        page = page.replace('<body>', '<body class="on-build-library">', 1)
        page = page.replace('<main class="config-page" hidden>',
                            '<main class="config-page" data-route-pending="prerender">', 1)
        return page.replace(
            slot, f'<div id="doc" class="doc" data-url="{html_mod.escape(at, quote=True)}">\n'
            + seo + "    </div>", 1)
    body = (
        '<div id="seo-fallback">\n' + seo + "  </div>\n"
        "  <script>document.getElementById('seo-fallback').remove()</script>\n  "
    )
    return page.replace("<body>\n  ", "<body>\n  " + body, 1)


def ship_share_names() -> None:
    """`site/share-names.json`: what a short link's preview needs to name a build
    — the frozen share order, each id's ENGLISH name, and the weapons whose
    evolution ids carry the weapon's own prefix. The worker reads it
    (worker/index.js §SHARE PREVIEW); the page never does, it has `META`."""
    order = [ln.strip()[2:].strip() for ln in
             (ROOT / "data" / "share_order.yaml").read_text(encoding="utf-8").splitlines()
             if ln.strip().startswith("- ")]
    names, prefixed = {}, set()
    for family in ("weapons", "mods", "arcanes", "evolutions"):
        for f in sorted((ROOT / "data" / family).rglob("*.yaml")):
            d = yload(f.read_text(encoding="utf-8"))
            if isinstance(d, dict) and d.get("id") and d.get("name"):
                names.setdefault(d["id"], str(d["name"]))
                if family == "evolutions" and d.get("weapon") and d["id"].startswith(d["weapon"] + "_"):
                    prefixed.add(d["weapon"])
    # A RIVEN STAT has no `name`: it is its card line without the hole and the
    # unit — the page's `rivenStatNameEn`, the same three steps.
    for f in sorted((ROOT / "data" / "rivens").glob("*.yaml")):
        pool = yload(f.read_text(encoding="utf-8"))
        if not isinstance(pool, dict):
            continue
        for s in pool.get("stats", []) or []:
            if isinstance(s, dict) and s.get("id") and s.get("text"):
                label = re.sub(r"^\s*[%s]\s*", "", str(s["text"]).replace("|val|", "", 1))
                names.setdefault(s["id"], re.sub(r"\s+", " ", label).strip())
    # WHAT A MEASUREMENT MAY NAME: an official scenario by its title (the name up
    # to its first " · " — the rest restates the fight), and an enemy.
    def titled(family, short=False):
        out = {}
        for f in sorted((ROOT / "data" / family).rglob("*.yaml")):
            d = yload(f.read_text(encoding="utf-8"))
            if isinstance(d, dict) and d.get("id") and d.get("name"):
                out[d["id"]] = str(d["name"]).split(" · ")[0] if short else str(d["name"])
        return out
    scenarios = titled("benchmarks", short=True)
    # …AND EVERY OTHER SCENE OF A RULER, by its cell id: a claim naming one the
    # table lacks is refused (`shareClaim`). Its title says the scene, since the
    # base title — the name up to its first " · " — is every cell's.
    for cell, base, rungs in ladder_cells():
        scenarios[cell] = " · ".join([scenarios[base], *(r["short"] for r in rungs)])
    (APP / "share-names.json").write_text(
        json.dumps({"order": order, "names": {i: names[i] for i in order if i in names},
                    "evolution_prefixed": sorted(prefixed),
                    "scenarios": scenarios, "enemies": titled("enemies")},
                   ensure_ascii=False, separators=(",", ":")),
        encoding="utf-8", newline="\n")


def weapon_facts(spec: dict) -> str:
    return (f"{spec['class'].replace('_', ' ').title()} · {spec['slot'].title()} · "
            f"Mastery Rank {spec.get('mastery_rank', 0)}")


@functools.cache
def zh_ui_table() -> dict:
    return yload((ROOT / "data" / "i18n" / "zh" / "ui.yaml").read_text(encoding="utf-8"))["ui"]


def zh_ui(english: str) -> str:
    """The Chinese overlay of one UI string, for the half of a <title> a Chinese
    search reads. Missing is a build failure: a title would ship English-only."""
    ui = zh_ui_table()
    if english not in ui:
        sys.exit(f"title: data/i18n/zh/ui.yaml has no {english!r}")
    return str(ui[english])


def titled_page(subject: str, what: str | None = None, zh: str | None = None) -> str:
    """ONE SHAPE for every served English title: "<subject> — <what> | WFSim".
    Localized pages get their own native titles at `/<lang>/...` (docs/UI.md §Page titles)."""
    tail = " · ".join(x for x in (what, zh) if x)
    return f"{subject}{' — ' + tail if tail else ''} | WFSim"


@functools.cache
def all_locale_names() -> dict[str, dict]:
    """Load localized weapon, Warframe and companion name tables for every edge-localized locale."""
    out = {}
    for code in SEO_TEMPLATES:
        tables = {}
        for filename in ("beast_claws.yaml", "companions.yaml", "names.yaml", "special_heavy.yaml", "zaws.yaml"):
            p = ROOT / "data" / "i18n" / code / filename
            if p.exists():
                names = yload(p.read_text(encoding="utf-8")) or {}
                for key in ("weapons", "warframes", "companions", "mods", "warframe_mods",
                            "auras", "companion_mods", "artifact_mods", "arcanes",
                            "warframe_arcanes", "artifact_arcanes"):
                    tables.setdefault(key, {}).update(names.get(key) or {})
        out[code] = tables
    for key, names in out["zh"].items():
        out["cn"][key] = {**names, **out["cn"].get(key, {})}
    return out


def localized_weapon_names(spec: dict) -> dict[str, str]:
    """Locale -> official localized weapon name (only entries differing from English)."""
    wid, name = spec["id"], spec["name"]
    inh = spec.get("inherits")
    tg = spec.get("transform_group")
    out = {}
    for code, tbl in all_locale_names().items():
        wmap = tbl.get("weapons") or {}
        val = wmap.get(wid) or (wmap.get(inh) if inh else None) or (wmap.get(tg) if tg else None)
        if val and val != name:
            out[code] = str(val)
    return out


def localized_entity_names(table: str, entity_id: str, name: str) -> dict[str, str]:
    """Locale -> official localized companion name (only entries differing from English)."""
    out = {}
    for code, tbl in all_locale_names().items():
        val = (tbl.get(table) or {}).get(entity_id)
        if val and val != name:
            out[code] = str(val)
    return out


def localized_warframe_names(fid: str, name: str) -> dict[str, str]:
    return localized_entity_names("warframes", fid, name)


def localized_companion_names(cid: str, name: str) -> dict[str, str]:
    return localized_entity_names("companions", cid, name)


def prerender(flagged: str, catalog: Path, release: str) -> None:
    """Write prerendered English root HTML pages, markdown twins, edge SEO data,
    robots.txt and multilingual sitemaps."""
    assets = yload((ROOT / "data" / "assets.yaml").read_text(encoding="utf-8"))
    eh_reads = yload((ROOT / "docs" / "mechanics" / "extra_hit_reads.yaml").read_text(encoding="utf-8"))
    eh_wids = {e["weapon_id"] for e in (eh_reads.get("entries") or []) if isinstance(e, dict) and e.get("weapon_id")}

    REASONS = unmodelled_reasons()
    summaries = subprocess.run(
        ["node", str(ROOT / "scripts" / "library_summaries.mjs"), str(APP), str(catalog)],
        cwd=ROOT, stdout=subprocess.PIPE, text=True, encoding="utf-8", check=True,
    )
    summary_docs = json.loads(summaries.stdout)
    archived_at = board_asof()
    seo_weapons: dict[str, dict[str, str]] = {}
    for spec in roster():
        wid, name = spec["id"], spec["name"]
        loc_names = localized_weapon_names(spec)
        cn = loc_names.get("zh")
        alt_list = list(dict.fromkeys(loc_names.values()))
        slug = url_slug(spec)
        seo_weapons[slug] = {"en": name, **loc_names}
        atk = spec["attack"]
        dmg = atk["damage"]
        total = sum(dmg.values())
        ms = atk.get("multishot", 1.0)
        facts = weapon_facts(spec)
        stats = (
            f"{total:g} base damage"
            + (f" x{ms:g} multishot" if ms != 1.0 else "")
            + f" ({', '.join(f'{k} {v:g}' for k, v in sorted(dmg.items()))}), "
            f"{atk['crit_chance'] * 100:g}% crit chance, {atk['crit_multiplier']:g}x crit "
            f"multiplier, {atk['status_chance'] * 100:g}% status chance"
        )
        title = f"{name} Simulated Builds & DPS | WFSim"
        best = board_best().get(wid, ())
        desc = (
            f"{name} builds simulated against real enemies — not paper DPS. "
            "Compare top KPM & DPS loadouts and optimize every slot, calibrated in-game."
        )
        card = f"og/{slug}.png"
        drew = og_card(APP / card, name, cn, facts, stats)
        og_img = SITE + url_path("/" + card) if drew else f"{SITE}/logo.svg"
        url = SITE + wiki_path(spec)

        names_of = gear_names()
        board_rows = []
        for rn, row in best:
            ruler, _, fight = rn.partition(" \u00b7 ")
            gear = [names_of.get(m, m) for m in (row.get("mods") or ())]
            if row.get("exilus"):
                gear.append(names_of.get(row["exilus"], row["exilus"]))
            gear += [names_of.get(a, a) for a in (row.get("arcanes") or ())]
            board_rows.append((ruler, fight, row.get("mode", "base").replace("_", " "),
                               row.get("shown") or f"{row['score']:.4g}", ", ".join(gear),
                               measured_record(row)))
        caveats = caveats_of(spec, REASONS)
        live_url = html_mod.escape(board_catalog_url(wid), quote=True)
        mech_links = []
        atk = spec.get("attack") or {}
        if (isinstance(atk, dict) and atk.get("trigger") == "held") or wid in ("torid", "boar", "boar_prime", "furis", "mk1_furis", "onos", "basmu", "athodai", "athodai_prime", "panthera", "panthera_prime"):
            mech_links.append('<a href="/mechanics/beam-weapons">Beam weapons mechanics</a>')
        if spec.get("weakness_bonus") is not None:
            mech_links.append('<a href="/mechanics/magnetic-electricity">Magnetic &amp; Electricity mechanics</a>')
        if wid in eh_wids:
            mech_links.append('<a href="/mechanics/extra-hits">Extra Hits &amp; hidden IPS mechanics</a>')
        if wid in (
            "latron_prime", "latron_wraith", "tenet_detron", "kuva_grattler", "grattler",
            "arbucep", "vondar", "zylok", "zylok_prime", "braton", "mk1_braton",
            "braton_prime", "braton_vandal", "burston", "burston_prime", "trumna",
            "trumna_prime", "opticor", "opticor_vandal", "ambassador", "battacor",
            "ferrox", "tenet_ferrox", "scourge", "scourge_prime", "enkaus",
            "phantasma", "phantasma_prime", "phage", "grimoire", "stug",
        ):
            mech_links.append('<a href="/mechanics/special-multishot">Special Multishot mechanics</a>')
        mech_html = (" · " + " · ".join(mech_links)) if mech_links else ""
        alt_html = (
            f" <span class=\"doc-alts\">({' · '.join(html_mod.escape(a) for a in alt_list)})</span>"
            if alt_list else ""
        )
        seo = (
            f"<p><strong>{html_mod.escape(name)}</strong>{alt_html} — "
            f"{html_mod.escape(facts)}. {html_mod.escape(stats)}.</p>"
            f'<p><a href="{live_url}">Current WFSim board data</a>{mech_html}</p>'
        )
        if archived_at and (APP / "board" / f"{wid}.json").exists():
            seo += (f'<div aria-label="Archived WFSim board, {archived_at}">'
                    f'<p>Archived WFSim board · {archived_at}</p>{summary_docs[wid]}</div>')
        out = APP / "weapons" / slug / "index.html"
        out.parent.mkdir(parents=True, exist_ok=True)
        page = shell(flagged, title, desc, url, og_img, seo, "w-name", name, alt_list)
        image = assets.get("weapons", {}).get(wid)
        if image:
            src = html_mod.escape("/img/" + image + ".webp", quote=True)
            page = page.replace('<img id="w-img" alt="" />', f'<img id="w-img" alt="" src="{src}" />', 1)
        past_the_scanner(lambda: put(out, page))
        alias = legacy_url_slug(spec)
        if alias:
            seo_weapons[alias] = seo_weapons[slug]
            old = APP / "weapons" / alias / "index.html"
            old.parent.mkdir(parents=True, exist_ok=True)
            past_the_scanner(lambda: put(old, page))
        markdown = weapon_md(spec, name, loc_names, facts, stats, board_rows, caveats)
        put(APP / "weapons" / (slug + ".md"), markdown)
        if alias:
            put(APP / "weapons" / (alias + ".md"), markdown)

    by_slot: dict = {}
    for s in roster():
        by_slot.setdefault(s["slot"], []).append(s)
    grid = ""
    for slot in equipment_slots():
        ws = by_slot.get(slot["id"])
        if slot["holds"] != "weapon" or not ws:
            continue
        links = ", ".join(f'<a href="{wiki_path(s)}">{html_mod.escape(s["name"])}</a>'
                          for s in ws)
        grid += (f"    <h2>{html_mod.escape(slot['name'])} "
                 f"({len(ws)})</h2>\n    <p>{links}</p>\n")
    wl_desc = (
        f"Every Warframe weapon WFSim models: {len(roster())} across "
        f"{len(by_slot)} slots. Build, 3D simulate and optimize every weapon in the browser."
    )
    (APP / "weapons").mkdir(parents=True, exist_ok=True)
    put(APP / "weapons" / "index.html", shell(
        flagged,
        titled_page(f"All {len(roster())} Warframe Weapons", "Builds & DPS Calculator"),
        wl_desc,
        SITE + "/weapons",
        f"{SITE}/logo.svg",
        f"    <p>{html_mod.escape(wl_desc)}</p>\n" + grid,
        "h-home",
        "Weapons",
    ))

    shell_pages = [
        (
            "support", "Support WFSim — Open-Source Warframe Calculator", "h-support", "Support",
            "How WFSim works, why its numbers can be checked, and what it counts. "
            "WFSim is a free, open-source Warframe calculator, AGPL-3.0.",
        ),
        (
            "download", "Download WFSim for Windows, Mac and Linux",
            "h-download", "Download",
            "WFSim as a Windows, Mac and Linux app: the same calculator and the same engine as "
            "the site, on your own machine. It opens instantly, works offline and "
            "updates itself. Free and open source, AGPL-3.0.",
        ),
        (
            "utility/fissures", titled_page("Warframe Void Fissures",
                                            "Live Steel Path & Void Storms"), "h-utility", "Utility",
            "Every Void Fissure open in Warframe now: the star chart, the Steel Path and "
            "Railjack's Void Storms, with each one's mission, node and time left, and "
            "reminders when the one you want opens.",
        ),
        (
            "utility/arbitrations", titled_page("Warframe Arbitrations",
                                                "Live & Next 14-Day Schedule"), "h-utility", "Utility",
            "Warframe's Arbitration this hour and every hour of the next fourteen days: "
            "mission, node and faction, filtered to the ones you play, with reminders "
            "when the one you want opens.",
        ),
        (
            "utility/dictionary", titled_page("Warframe Dictionary",
                                              "Official Item Names in 15 Languages"), "h-utility", "Utility",
            "Look up Warframe names across 15 languages, including Chinese, Japanese, Korean, "
            "Portuguese, Spanish and Russian, or paste chat text to identify linked items.",
        ),
        (
            "utility/drops", titled_page("Warframe Drop Tables",
                                         "Official Mod, Relic & Resource Drops"), "h-utility", "Utility",
            "Look up where any Warframe Mod, Relic, Resource, Arcane, or Blueprint drops: "
            "official mission rotations, bounty stages, enemy drop chances, relic refinement "
            "rates, Vaulted status, and open Void Fissures.",
        ),
        (
            "operator", titled_page("Operator Focus Schools", "Warframe Build Calculator"),
            "op-name", "Operator",
            "The Operator a Warframe build refers to: the active Focus school, and which "
            "of its nodes that need an Operator action to count as running.",
        ),
        (
            "benchmark", titled_page("Warframe Weapon Benchmark Leaderboard", "Best Builds Ranked"),
            "h-benchmark", "Benchmark",
            "One ruler, every weapon: each Warframe weapon's best build, ranked under the "
            "same fight, every score computed by the WFSim 3D combat engine.",
        ),
        (
            "compute", titled_page("Compute Together",
                                   "Community Distributed Warframe Simulation"), None, "Compute together",
            "The volunteers' devices compute WFSim's free features together. Everything "
            "they compute is free for every player, and WFSim never makes money from it.",
        ),
        (
            "contributors", titled_page("Contributors",
                                        "Community Compute & Calibration"), None, "Contributors",
            "The volunteers whose devices compute WFSim's free features together. Everything "
            "they compute is free for every player, and WFSim never makes money from it.",
        ),
        (
            "community/projects", titled_page("Community Projects",
                                             "Independent Tools Built Around WFSim"),
            None, "Community Projects",
            "Discover independent projects built around WFSim and verified by WFSim.",
        ),
    ]
    for path, title, hero, nav, desc in shell_pages:
        (APP / path).mkdir(parents=True, exist_ok=True)
        (APP / path / "index.html").write_text(
            shell(
                flagged,
                title,
                desc,
                f"{SITE}/{path}",
                f"{SITE}/logo.svg",
                f"    <p>{html_mod.escape(desc)}</p>\n"
                f'    <p><a href="{SITE}/">wfsim.app</a></p>\n',
                hero,
                nav,
            ),
            encoding="utf-8",
            newline="\n",
        )

    frame_urls = []
    frame_specs = []
    seo_warframes: dict[str, dict[str, str]] = {}
    last = lambda f: (f.stem.startswith("prototype"), f.name)
    for f in sorted((ROOT / "data" / "warframes").glob("*.yaml"), key=last):
        spec = yload(f.read_text(encoding="utf-8"))
        name = spec["name"]
        slug = wiki_slug(name)
        seo_warframes[slug] = {"en": name, **localized_warframe_names(spec["id"], name)}
        file = "warframes/" + slug
        path = url_path("/" + file)
        stat_bits = [f"{k.title()} {spec[k]:g}" for k in ("health", "shield", "armor", "energy", "sprint") if spec.get(k) is not None]
        abilities = [str(a).replace("_", " ").title() for a in (spec.get("abilities") or ())]
        passive = str(spec.get("passive") or "").replace("\n", " ").strip()
        desc = (f"{name} builds with resolved stats and abilities. "
                "Build and test full Warframe loadouts in WFSim.")
        seo_bits = [f"    <p>{html_mod.escape(desc)}"
                    + (f" Base stats: {html_mod.escape(', '.join(stat_bits))}." if stat_bits else "")
                    + "</p>\n"]
        if abilities:
            seo_bits.append(f"    <p>Abilities: {html_mod.escape(', '.join(abilities))}.</p>\n")
        if passive:
            seo_bits.append(f"    <p>Passive: {html_mod.escape(passive)}</p>\n")
        out = APP / file / "index.html"
        out.parent.mkdir(parents=True, exist_ok=True)
        put(out, shell(flagged, f"{name} Warframe Builds & Stats | WFSim",
                       desc, SITE + path,
                       f"{SITE}/logo.svg", "".join(seo_bits),
                       "wf-name", name))
        frame_urls.append(SITE + path)
        frame_specs.append((name, path, stat_bits, abilities))

    companion_urls = []
    companion_specs = []
    seo_companions: dict[str, dict[str, str]] = {}
    for f in sorted((ROOT / "data" / "companions").glob("*.yaml"), key=last):
        spec = yload(f.read_text(encoding="utf-8"))
        cid, name = spec.get("id", f.stem), spec["name"]
        slug = wiki_slug(name)
        loc_c = localized_companion_names(cid, name)
        alt_c = list(dict.fromkeys(loc_c.values()))
        seo_companions[slug] = {"en": name, **loc_c}
        file = "companions/" + slug
        path = url_path("/" + file)
        cstats = spec.get("stats") or {}
        stat_bits = [f"{k.title()} {cstats[k]:g}" for k in ("health", "shield", "armor") if cstats.get(k) is not None]
        kind = str(spec.get("kind") or "companion").replace("_", " ").title()
        desc = f"{name} companion builds with resolved stats and compatible weapons in WFSim."
        seo_c = (f"    <p>{html_mod.escape(desc)} {html_mod.escape(kind)}."
                 + (f" Base stats: {html_mod.escape(', '.join(stat_bits))}." if stat_bits else "")
                 + "</p>\n")
        if alt_c:
            seo_c += f"    <p>Localized names: {html_mod.escape(' · '.join(alt_c))}</p>\n"
        out = APP / file / "index.html"
        out.parent.mkdir(parents=True, exist_ok=True)
        put(out, shell(flagged, f"{name} Companion Builds & Stats | WFSim",
                       desc, SITE + path,
                       f"{SITE}/logo.svg", seo_c,
                       "comp-name", name, alt_c))
        companion_urls.append(SITE + path)
        companion_specs.append((name, path, kind, stat_bits, loc_c))

    mod_urls = []
    seo_mods: dict[str, dict[str, str]] = {}
    mod_sources = (
        ("mods", "Weapon Mod", ROOT / "data" / "mods"),
        ("warframe_mods", "Warframe Mod", ROOT / "data" / "warframe_mods"),
        ("auras", "Aura", ROOT / "data" / "auras"),
        ("companion_mods", "Companion Mod", ROOT / "data" / "companion_mods"),
        ("artifact_mods", "Operator Mod", ROOT / "data" / "artifact_mods"),
    )
    for tbl, kind_label, folder in mod_sources:
        if not folder.exists():
            continue
        for f in sorted(folder.rglob("*.yaml")):
            spec = yload(f.read_text(encoding="utf-8"))
            if not isinstance(spec, dict) or not spec.get("name"):
                continue
            mid, name = str(spec.get("id") or f.stem), str(spec["name"])
            slug = wiki_slug(name)
            if slug in seo_mods:
                continue
            loc_m = localized_entity_names(tbl, mid, name)
            alt_m = list(dict.fromkeys(loc_m.values()))
            seo_mods[slug] = {"en": name, **loc_m}
            file = "mods/" + slug
            path = url_path("/" + file)
            pol = str(spec.get("polarity") or "").title()
            rar = str(spec.get("rarity") or "").title()
            mr = spec.get("max_rank")
            drain = spec.get("base_drain", spec.get("drain"))
            meta_bits = [kind_label]
            if rar:
                meta_bits.append(rar)
            if pol:
                meta_bits.append(f"{pol} polarity")
            if drain is not None:
                meta_bits.append(f"Base drain {drain}" + (f", max rank {mr}" if mr is not None else ""))
            desc = (f"{name} ({kind_label}) — exact per-rank stats, WFSim engine rules, "
                    "compatibility, board adoption and official drops.")
            seo_m = f"    <p>{html_mod.escape(desc)} {html_mod.escape(' · '.join(meta_bits))}.</p>\n"
            raw_desc = str(spec.get("description") or "").replace("\n", " ").strip()
            if raw_desc:
                seo_m += f"    <p>{html_mod.escape(raw_desc)}</p>\n"
            if alt_m:
                seo_m += f"    <p>Localized names: {html_mod.escape(' · '.join(alt_m))}</p>\n"
            out = APP / file / "index.html"
            out.parent.mkdir(parents=True, exist_ok=True)
            put(out, shell(flagged, f"{name} — Warframe Mod Stats & Engine Rules | WFSim",
                           desc, SITE + path,
                           f"{SITE}/logo.svg", seo_m,
                           "ent-name", name, alt_m))
            mod_urls.append(SITE + path)

    mod_idx_desc = (f"Browse all {len(mod_urls)} Warframe weapon, Warframe, aura, companion and "
                    "operator mods modelled in WFSim with per-rank values, engine rules and board adoption.")
    (APP / "mods").mkdir(parents=True, exist_ok=True)
    put(APP / "mods" / "index.html", shell(
        flagged, "Warframe Mods Database & Engine Rules | WFSim",
        mod_idx_desc, f"{SITE}/mods", f"{SITE}/logo.svg",
        f"    <p>{html_mod.escape(mod_idx_desc)}</p>\n",
        "ent-name", "Mods"))

    arcane_urls = []
    seo_arcanes: dict[str, dict[str, str]] = {}
    arcane_sources = (
        ("arcanes", "Weapon Arcane", ROOT / "data" / "arcanes"),
        ("warframe_arcanes", "Warframe Arcane", ROOT / "data" / "warframe_arcanes"),
        ("artifact_arcanes", "Operator Arcane", ROOT / "data" / "artifact_arcanes"),
    )
    for tbl, kind_label, folder in arcane_sources:
        if not folder.exists():
            continue
        for f in sorted(folder.rglob("*.yaml")):
            spec = yload(f.read_text(encoding="utf-8"))
            if not isinstance(spec, dict) or not spec.get("name"):
                continue
            aid, name = str(spec.get("id") or f.stem), str(spec["name"])
            if aid == "none":
                continue
            slug = wiki_slug(name)
            if slug in seo_arcanes:
                continue
            loc_a = localized_entity_names(tbl, aid, name)
            alt_a = list(dict.fromkeys(loc_a.values()))
            seo_arcanes[slug] = {"en": name, **loc_a}
            file = "arcanes/" + slug
            path = url_path("/" + file)
            rar = str(spec.get("rarity") or "").title()
            mr = spec.get("max_rank")
            meta_bits = [kind_label]
            if rar:
                meta_bits.append(rar)
            if mr is not None:
                meta_bits.append(f"Max rank {mr}")
            desc = (f"{name} ({kind_label}) — exact per-rank effects, WFSim engine rules, "
                    "board adoption and official drops.")
            seo_a = f"    <p>{html_mod.escape(desc)} {html_mod.escape(' · '.join(meta_bits))}.</p>\n"
            raw_desc = str(spec.get("description") or "").replace("\n", " ").strip()
            if raw_desc:
                seo_a += f"    <p>{html_mod.escape(raw_desc)}</p>\n"
            if alt_a:
                seo_a += f"    <p>Localized names: {html_mod.escape(' · '.join(alt_a))}</p>\n"
            out = APP / file / "index.html"
            out.parent.mkdir(parents=True, exist_ok=True)
            put(out, shell(flagged, f"{name} — Warframe Arcane Effects & Engine Rules | WFSim",
                           desc, SITE + path,
                           f"{SITE}/logo.svg", seo_a,
                           "ent-name", name, alt_a))
            arcane_urls.append(SITE + path)

    arc_idx_desc = (f"Browse all {len(arcane_urls)} Warframe weapon, Warframe and operator "
                    "arcanes modelled in WFSim with per-rank effects, engine rules and board adoption.")
    (APP / "arcanes").mkdir(parents=True, exist_ok=True)
    put(APP / "arcanes" / "index.html", shell(
        flagged, "Warframe Arcanes Database & Engine Rules | WFSim",
        arc_idx_desc, f"{SITE}/arcanes", f"{SITE}/logo.svg",
        f"    <p>{html_mod.escape(arc_idx_desc)}</p>\n",
        "ent-name", "Arcanes"))

    # Compact edge SEO localization dictionary read once per Worker isolate.
    weapon_count = len(roster())
    locales_out = {}
    for code, template in SEO_TEMPLATES.items():
        t = dict(template)
        t["pages"] = {
            p: [pair[0].replace("{n}", str(weapon_count)), pair[1]]
            for p, pair in t["pages"].items()
        }
        locales_out[code] = t
    put(APP / "seo-i18n.json", json.dumps(
        {"locales": locales_out, "weapons": seo_weapons, "warframes": seo_warframes,
         "companions": seo_companions, "mods": seo_mods, "arcanes": seo_arcanes},
        ensure_ascii=False, separators=(",", ":"),
    ))

    method_urls = ship_method(flagged, release)
    reuse_urls = ship_reuse(flagged)
    style_href = re.search(r'href="(/asset/style\.[^"]+\.css)"', flagged).group(1)
    mechanics_urls, mechanics_entries = mechanics_site.ship_mechanics(
        ROOT, APP, SITE, style_href, roster(), wiki_path, put, og_card_fn=og_card, release=release
    )
    localized_paths = (["/", "/weapons", "/mods", "/arcanes"]
                       + [f"/{path}" for path, *_ in shell_pages]
                       + [wiki_path(s) for s in roster()]
                       + [u[len(SITE):] for u in frame_urls]
                       + [u[len(SITE):] for u in companion_urls]
                       + [u[len(SITE):] for u in mod_urls]
                       + [u[len(SITE):] for u in arcane_urls])
    articles_by_lang = {code: [] for code, _, _ in SEO_LOCALES}
    articles_by_lang["en"] = []
    for url in method_urls + reuse_urls + mechanics_urls:
        prefix = url.removeprefix(SITE + "/").split("/", 1)[0]
        articles_by_lang[prefix if prefix in articles_by_lang else "en"].append(url)
    en_urls = [SITE + p for p in localized_paths] + articles_by_lang["en"]
    lastmod = sitemap_lastmod(archived_at)
    lastmod_tag = f"<lastmod>{lastmod}</lastmod>" if lastmod else ""

    def write_urlset(filename: str, page_urls: list[str]) -> str:
        body = ('<?xml version="1.0" encoding="UTF-8"?>\n'
                '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n'
                + "".join(f"  <url><loc>{html_mod.escape(u)}</loc>{lastmod_tag}</url>\n" for u in page_urls)
                + "</urlset>\n")
        xml_tree.fromstring(body.encode("utf-8"))
        put(APP / filename, body)
        return f"{SITE}/{filename}"

    sitemap_locs = [write_urlset("sitemap-en.xml", en_urls)]
    for code, _hl, _hfl in SEO_LOCALES:
        loc_urls = [SITE + f"/{code}" + ("" if p == "/" else p) for p in localized_paths] + articles_by_lang[code]
        sitemap_locs.append(write_urlset(f"sitemap-{code}.xml", loc_urls))
    sitemap_index = ('<?xml version="1.0" encoding="UTF-8"?>\n'
                     '<sitemapindex xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n'
                     + "".join(f"  <sitemap><loc>{html_mod.escape(u)}</loc>{lastmod_tag}</sitemap>\n" for u in sitemap_locs)
                     + "</sitemapindex>\n")
    xml_tree.fromstring(sitemap_index.encode("utf-8"))
    put(APP / "sitemap.xml", sitemap_index)
    put(APP / "robots.txt", robots_txt())
    put(APP / f"{INDEXNOW_KEY}.txt", f"{INDEXNOW_KEY}\n")
    ship_agent_files(by_slot, mechanics_entries, frame_specs, companion_specs)
    ship_privacy(flagged)
    named = ", ".join("/" + path for path, *_ in shell_pages)
    print(f"prerendered {weapon_count} weapon pages + "
          f"{len(frame_urls)} Warframe pages + {len(companion_urls)} companion pages + /weapons + "
          f"{named} + {len(method_urls)} method pages + {len(reuse_urls)} reuse pages + {len(mechanics_urls)} mechanics pages + "
          f"{len(sitemap_locs)} sitemaps + robots.txt + seo-i18n.json — "
          f"{WROTE[0]} written, {WROTE[1]} already current")


# All major search, retrieval, grounding and AI model crawlers are welcome on
# public pages and markdown twins; dynamic `/api/` endpoints stay disallowed
# except the public read-only published board catalog (`/api/board/pages`).
DISCOVERY_CRAWLERS = (
    "OAI-SearchBot", "ChatGPT-User", "Claude-SearchBot", "Claude-User",
    "Amzn-SearchBot", "Amzn-User", "PerplexityBot", "Perplexity-User",
    "meta-externalfetcher",
)
TRAINING_AND_CORPUS_CRAWLERS = (
    "GPTBot", "ClaudeBot", "Applebot-Extended", "Google-Extended", "Amazonbot",
    "meta-externalagent", "Bytespider", "CCBot",
)

# WHERE AN AGENT CALLS WFSIM, and what it is told WFSim is: the MCP server
# (`mcp/`) and the table it runs, read through `scripts/dump_headless.mjs` so
# every surface below says what the server does and nothing it does not.
MCP_URL = "https://mcp.wfsim.app/mcp"
A2A_URL = "https://mcp.wfsim.app/a2a"
AGENT_TERMS = "It runs in the browser, free, and its source is open (AGPL-3.0)."
SKILL_NAME = "wfsim-weapon-builds"


@functools.lru_cache(maxsize=1)
def headless() -> dict:
    """`{about, tools}` from the headless table — docs/AGENT.md §"Headless queries"."""
    r = subprocess.run(("node", str(ROOT / "scripts" / "dump_headless.mjs")), cwd=ROOT,
                       capture_output=True, text=True, encoding="utf-8")
    if r.returncode != 0:
        sys.exit(f"headless: scripts/dump_headless.mjs failed\n{r.stderr}")
    return json.loads(r.stdout)


def agent_summary() -> str:
    return f"{headless()['about']} {AGENT_TERMS}"


def robots_txt() -> str:
    all_ai = "".join(f"User-agent: {a}\n" for a in (*DISCOVERY_CRAWLERS, *TRAINING_AND_CORPUS_CRAWLERS))
    return (f"# Creator and crawler policy: {SITE}/reuse\n\n"
            "User-agent: *\nAllow: /\nAllow: /api/board/pages\nDisallow: /api/\n\n"
            f"{all_ai}Allow: /\nAllow: /api/board/pages\nDisallow: /api/\n\n"
            f"Sitemap: {SITE}/sitemap.xml\n")


def md_cell(text: str) -> str:
    return str(text).replace("|", "\\|").replace("\n", " ")


def weapon_md(spec, name, loc_names, facts, stats, board_rows, caveats) -> str:
    """The weapon page as markdown — the same published facts as the page's
    description state, from the same values, for a reader that runs no script."""
    url = SITE + wiki_path(spec)
    out = f"# {name}\n\n"
    if isinstance(loc_names, dict) and loc_names:
        pairs = " · ".join(f"{code}: {val}" for code, val in loc_names.items())
        out += f"Localized names: {pairs}\n\n"
    elif isinstance(loc_names, str) and loc_names:
        out += f"Chinese name: {loc_names}\n\n"
    out += f"{facts}. {stats}.\n\n"
    out += f"Current published rankings and revisions: {board_catalog_url(spec['id'])}\n\n"
    if board_rows and board_asof():
        out += f"## Archived riven-free leaders · {board_asof()}\n\n"
        out += ("A score belongs to its ruler: compare it only with scores under "
                f"the same ruler ({SITE}/method#ruler).\n\n")
        out += ("Each row is measured on its own, and says when and by which WFSim commit; "
                "the game and WFSim both change, so an older row may be behind.\n\n")
        out += "| Ruler | Fight | Mode | Score | Build | Measured |\n| --- | --- | --- | ---: | --- | --- |\n"
        for row in board_rows:
            out += "| " + " | ".join(md_cell(c) for c in row) + " |\n"
        out += "\n"
    if caveats:
        out += "## Not modelled here\n\n" + "".join(f"- {c}\n" for c in caveats) + "\n"
    out += f"## In WFSim\n\n- Build, simulate and optimize it: {url}\n"
    if (APP / "board" / f"{spec['id']}.json").exists():
        out += f"- Archived board JSON: {SITE}/board/{spec['id']}.json\n"
    out += f"- [Using and citing WFSim]({SITE}/reuse)\n"
    return out


def skill_md() -> str:
    tools = "".join(f"- `{t['name']}`: {t['description']}\n" for t in headless()["tools"])
    return f"""---
name: {SKILL_NAME}
description: Look up a Warframe weapon's stats and its best measured riven-free builds on WFSim, and give the reader a link that opens the build in the calculator.
---

# WFSim weapon builds

{agent_summary()}

## Call it over MCP

{MCP_URL} (Streamable HTTP, no sign-in) offers these tools, all read-only:

{tools}
## Look up a weapon

1. Find it in the roster, {SITE}/weapons.md. A weapon's address is the Warframe
   wiki's page name: {SITE}/weapons/<Wiki_Name>, for example {SITE}/weapons/Soma_Prime.
2. Read it as markdown: request that address with `Accept: text/markdown`, or
   append `.md`. It states the base stats and modelling limits, and links to
   the current published board.
3. Give the reader the address without `.md`. It opens the weapon in the
   calculator, where they can change the build and run the fight themselves.

## Read the board as JSON

- {BOARD_CATALOG} lists each published weapon and ruler, its leaders and its
  revision. Filter with `weapon` and continue using the returned `next` as `after`.
- {SITE}/api/board/pages reads the rows. Pass `weapon`, `ruler` and the catalog's
  `revision`. Use the returned `next` as `after` to continue within that revision.

## Quoting a number

- A score belongs to its ruler. Compare scores only under the same ruler, and
  quote the ruler's name with the number.
- Credit [WFSim]({SITE}/reuse) with a link to the weapon page or shared build.
- Quote the measurement time on the row, or the stated archive date when citing
  an archived score.

## Judging a build

{SITE}/method.md states how WFSim judges a build, each rule with the in-game
readings behind it; `shell_method_read` returns the same over MCP. Apply it
when comparing builds or explaining why one is better:

{method_rules()}"""


def method_rules() -> str:
    """Each concept's way to apply it, under its rule — what a model is told to do."""
    m = yload((ROOT / "data" / "concepts.yaml").read_text(encoding="utf-8"))
    return "".join(f"- **{c['title']}** ({SITE}/method#{c['id']}). " + " ".join(c["apply"]) + "\n"
                   for c in m["concepts"])


# WHAT WFSIM KEEPS ABOUT A PERSON, stated where Google, Discord and GitHub
# require a sign-in's site to state it. A plain page outside the app: it has to
# read with no script, and it is the one page a provider's reviewer opens.
# docs/ACCOUNTS.md owns the rules; this states them to the reader, and changes
# in the commit that changes one.
PRIVACY_BODY = """
<h1>Privacy</h1>
<p>WFSim is a free Warframe calculator. Building, simulation, solving and reading
the Build Library work without an account. Recommending builds requires one.
This page says what it keeps, and why.</p>

<h2>Without an account</h2>
<ul>
<li>Your builds, scenarios and rivens stay in your own browser. Calculation
requests and reports in the task center are saved there too. If you choose
community execution, its volunteers receive the calculation inputs. A random
browser secret retrieves the report; WFSim stores its hash, without an account
association. Clearing that secret loses access. Optimization and appraisal
requests expire after 14 days; simulation requests after 30 days. Shared
calculation inputs and reports are deleted after their last
request expires. Aggregate contributions remain.</li>
<li>Accepted calculation witnesses are credited even while anonymous. If you
show your name on the contribution ranking, calculation records also link to
your public profile and resolve your current name. Current board attribution
follows the latest published measurement. Optimization records show the last
14 days; cumulative signature counts remain. Public calculation records reveal
no private report or input.</li>
<li>Usage is counted under a random id your browser keeps, with no cookie, only
to measure how WFSim itself is used; it is never shared, sold or combined with
anything else. Your IP address is not kept: the country your connection comes
from is read from it as the count arrives, and kept with the count. Each count
is kept for 90 days, under a hash of the id rather than the id itself; after
that only daily totals that name no one remain. Cloudflare's analytics keeps
a copy for three months, where one browser's counts cannot be deleted. The id
is replaced after 13 months. A browser that sends Do Not Track or Global Privacy Control is not
counted at all, and <a href="/support#usage">the support page</a> says what is
counted, lets you turn it off, and deletes what WFSim's database keeps under your id.</li>
<li>The public library stores the build and submission day without a submitter name. If you are signed in when you send it, the request to compute
it also carries a code made from your account, which only your account can be
matched to, so that no one person's builds can take more than a fair share of
the community's computers. The code is deleted once the build is computed or
withdrawn, and never appears on the public leaderboard or in its backup. Sent
signed out, nothing about you is kept with it.
A short share link stores the build it links to.</li>
<li>If you enable <em>My explorations</em> in the simulator, this browser sends
your profile identifier with future individual submissions to check the signed-in
account. A separate private record keeps the build, exact time, admission status,
available scores, best observed group rank, record improvements and optional
compute preference under an account-derived code. Only you can view or copy
these records. A copy can disclose the build and time to its recipients.
The preference lets linked volunteer devices try eligible tasks first for up to
24 hours. The browser remembers both choices for this account. Turning off
history stops new records. Existing entries are in your account download and
remain until you delete them or the account. Deleting them leaves the anonymous
public build and independent score evidence intact.</li>
<li>A riven screenshot you read on the Rivens tab is read inside your browser and
does not leave it. Only if you tick <em>Send this read and your corrections</em>
in the review window and press OK does WFSim receive the rectangle around the
card's stats, the lines read from it, what they were first read as and what you
confirmed, to make reading better. This browser remembers the box
for next time, and you can untick it there whenever you like. It is kept for up to 365
days and carries no account, address or other identifier — so it cannot be
traced back to you, nor withdrawn once sent.</li>
</ul>

<h2>With an account</h2>
<p>Recommendations keep your account, the public build identity and its UTC
vote date. Today's pending recommendation may be withdrawn before UTC midnight.
Settled recommendations and permanent recommendation points remain until you
delete your account, including after their popularity weight expires. Your
history is private and included in your account export; public popularity
contains totals without voter identities.</p>
<p>An account is a random id with a name: a username, which starts as
<code>user_</code> and six random characters until you choose one, and a display
name if you set one. A name you give up is held for seven days so nobody else
can take it at once. A display name that breaks the naming rules is hidden, so
others see your username, and your account page says why; if WFSim hides one by
hand, it keeps that name and the reason until you change it.</p>
<p>You reach an account through up to four ways to sign in —
Google, Discord, GitHub and an email address — and for each one you link WFSim
keeps:</p>
<ul>
<li>which service it is, and that service's id for you;</li>
<li>a name to show you on your account page: your Google address, your Discord
or GitHub name, or your email address;</li>
<li>when you linked it.</li>
</ul>
<p>A computer computes for WFSim only after you turn it on, and you can turn it
off on the <a href="/compute">compute page</a> at any time, which stops it at
once. While it is on it computes the leaderboard's scores and the riven gains
asked about in chats, only while a WFSim page is open: one processor core while
you use the computer, stepping aside when you use the calculator, and up to 30%
of its cores while it is idle, which you can change in the compute menu at the
top. It pauses on battery and never runs on a phone. WFSim keeps,
for that browser: a random id it made, so its answers can be told apart and a
false one refused; which statement you agreed to and when; the points its
answers earned, by day; and when it last answered. Nothing else about the
computer is sent, and none of it is joined to you unless you sign in.</p>
<p>A browser you are signed in on while it computes is counted as yours: WFSim
joins its random id to your account, with a name for it that your browser
guesses from its system and browser (such as "Mac · Chrome") and you can change
or remove, and the work it computed is counted under your account. Your points then appear on the public
contributors' ranking without your name. Only if you choose to show it does the
ranking show your display name (or your username, if you have none), your public
profile link and any mark your account carries; you can take it back at any time.
Public ranking entries for named contributors (points, ranks and changes over
time) and site-wide totals are public community data that WFSim and community
statistics tools may archive and display for trends, distributions and curves.
Switching back to anonymous hides your name on WFSim right away and removes it
from the next published ranking so compliant tools stop updating and hide your
personal curve, though WFSim cannot delete copies independently saved elsewhere.
WFSim also hosts a read-only copy of the community statistics tool Sim.DCStat at
<a href="https://stats.wfsim.app">stats.wfsim.app</a> on its own origin
(separate from your WFSim login session), which samples only the public
contributors ranking and clears a contributor's stored personal curve on its
next hourly sample after they switch back to anonymous.
Anonymous rows are never named, use a daily-rotating key, and are counted only
in totals, distributions and unnamed slots. Your devices, hourly ledger,
exploration history and Merit ledger stay private to your signed-in account on
WFSim and are never shared with third-party tools. A calculation signature identifies work on a score. It never identifies a build submitter.
Those points also mint your account's merit: WFSim keeps its balance and a
record of each time it was minted or spent, which only you can see; only the
totals over everyone are public.</p>
<p>What WFSim tells your account — a message from WFSim, or that your membership
is ending — is kept for 180 days, with the moment you last opened your
notifications. Only you can see it, it is in your download, and it goes with
the account. What WFSim tells everyone is kept until it expires. Notices about
your account's current state, such as a device taking a break from computing,
are worked out when you look and never kept.</p>
<p>With an email address you also choose a password. WFSim keeps it only as a
salted, slow hash that cannot be turned back into the password. Mail is sent only
to prove an address — when you register it, link it or reset its password — and
the code in it is kept as a hash for ten minutes. A signed-in browser is kept as
the hash of a random token (the cookie <code>wfsim_session</code>, 90 days).
WFSim does not keep your IP address, or the access token a service hands back —
that is read once for your id and dropped.
Two accounts are never merged by WFSim: a way to sign in belongs to one account,
and moves only if you remove it from one and add it to another.</p>
<p>If Discord is one of your ways to sign in, WFSim gives your Discord account a
role in the WFSim Discord server that matches your account — Verified, and WFSim
Member or WFSim Patron while you hold one — and takes it back within a day of
your removing Discord or deleting the account.</p>
<p>If you ask for an invite to WFSim's in-game clan, the in-game name you type
is sent with your username to WFSim as a Discord message. WFSim keeps no copy of
it.</p>
<p>Feedback you send from the bar keeps what you wrote, the page you were on,
the share link of the build on screen, the app's release, and any screenshots
you attach, with your account. WFSim reads it; nobody else does. It is sent to
WFSim as a Discord message, is in your export, and is deleted with the
account.</p>

<h2>Nona</h2>
<p>Nona, the assistant in the page, runs on an AI service you choose and a key
you give her. Your questions, and what she reads from the page to answer them,
go from your browser straight to that service — some of them are in mainland
China, some elsewhere — under its own terms; WFSim never sees them. Your key
stays in this browser, for this session unless you ask it to be remembered;
conversations and what she remembers are kept in this browser. WFSim counts
only that Nona was opened and asked, never what was said. Her answers are
generated by AI, and say so.</p>

<h2>The QQ bot</h2>
<p>In a QQ group or chat with WFSim's bot, QQ sends WFSim the messages that
mention it, with the openids QQ gives the sender and the group. WFSim keeps each
for a day, to answer it, and then deletes it. A riven you ask about keeps your
riven's stats and where to answer for a day as well. The bot runs on a server
of Tencent Cloud in Guangzhou.</p>

<h2>AI agents</h2>
<p>An AI agent can register with WFSim and get a key, which WFSim keeps only as a
hash, with the name the agent gives and when it was last used. It acts for your
account only after you give it a code WFSim mails to your address. Your account
page lists every agent acting for it and disconnects one in a click; deleting
the account deletes them.</p>

<div data-ext="privacy-buying"></div>

<h2>Build sync</h2>
<p>With an account, what you save — builds, fights, searches, rivens, enemies,
Warframe, companion and Operator builds, and reminders — is kept with your account, so every
browser signed in to it holds the same. Each item is kept as your browser stores
it, without its measured results, with when it last changed. An item you delete
is kept for 30 days, so you can restore it from Cloud sync; after that only a
note that it was deleted remains, so every browser drops it. It is in your data
download, and deleting the account deletes it with the account; your browser
keeps its own copy either way.</p>

<h2>Where it is kept</h2>
<p>The site, the leaderboard and accounts are kept by Cloudflare, outside
mainland China; making an account agrees to that, on its own. The Windows
client's updates are served from Tencent Cloud in Shanghai, and the QQ bot runs
in Guangzhou; neither keeps anything about you beyond what is said above.</p>

<h2>Children</h2>
<p>WFSim's calculator needs no account and collects nothing that names you. An
account is for people aged 14 or over; under 14, make one only with a parent's
or guardian's consent.</p>

<h2>Who else handles it</h2>
<ul>
<li data-ext="privacy-processor"></li>
<li><b>Cloudflare</b> hosts the site and the database, and delivers the verification mail;
its delivery log keeps the address a code was sent to for up to 30 days.</li>
<li><b>Google, Discord and GitHub</b> handle a sign-in you choose to make with them.</li>
</ul>
<p>Nothing is sold, and nothing is shared for advertising. Questions about any
of this: <a href="mailto:magenie33@moginlabs.com">magenie33@moginlabs.com</a>.</p>

<h2>How it is kept safe</h2>
<ul>
<li>Every page and every call to the site goes over HTTPS.</li>
<li>Passwords, sign-in tokens and emailed codes are kept only as hashes; a
password's hash is also keyed with a secret the database does not hold, so a
copy of the database alone cannot test a guess.</li>
<li data-ext="privacy-card"></li>
<li>Account data lives in its own database, apart from the one the public
leaderboard is backed up from, and only the operator of WFSim can reach it.</li>
<li>Sign-in endpoints are rate-limited. Cookie-authenticated changes require
same-origin JSON; claimed credentials may act for their account through the
documented feature routes.</li>
</ul>

<h2>Your control</h2>
<ul>
<li>Download everything held about your account from the account panel.</li>
<li>Remove any way to sign in. Removing the last one deletes the account.</li>
<li>Delete the account: asked from a sign-in made in the last 10 minutes, it is
carried out 7 days later, and signing in before then lets you cancel. Then the
account and everything synced to it are gone, and the points its devices earned
move to an official pool that records no name. The database keeps a
point-in-time history for up to 30 days, after which no copy remains.</li>
</ul>

<h2>隐私（中文）</h2>
<p>WFSim 是免费的 Warframe 计算器，配装、模拟、求解和浏览配装库不需要账号；推荐配装需要注册并登录。</p>
<p>推荐会保存你的账号、配装的公开标识及推荐的 UTC 日期。当天待结算的推荐可在 UTC 0 点前撤销；已结算的推荐及永久推荐积分保留到你删除账号，包括热度归零后的记录。推荐历史只有你能查看，并包含在账号数据导出中；公开热度只有合计，不包含推荐者的身份。</p>
<ul>
<li><b>不登录时：</b>配装、场景、裂罅只保存在你自己的浏览器里。使用统计记在浏览器保存的一个随机编号下，不设置 cookie，只用于了解 WFSim 自身的使用情况，从不共享、出售或与其他信息合并；不保存 IP 地址，只在统计到达时由连接判断所在国家或地区，与统计一起保存。每条统计以编号的哈希（而不是编号本身）保存 90 天，之后只留下不指向任何人的每日总数；Cloudflare 的统计服务另存一份三个月，其中单个浏览器的记录无法删除。编号满 13 个月会自动更换。浏览器开启「请勿追踪」或「全球隐私控制」时完全不统计；在
<a href="/support#usage">支持页面</a>可以查看统计内容、关闭统计，或删除 WFSim 数据库里这个编号下的统计记录。提交到排行榜的只有配装本身。</li>
<li><b>帮忙计算与贡献榜统计：</b>默认关闭，你在页面右下角或「我的计算」里开启后才会运行；只在电脑上开着 WFSim 时计算排行榜和裂罅收益；你在用电脑时只占一个核心、使用计算器时立刻让路，电脑空闲时最多使用 30% 的核心（可在顶部计算菜单调整），用电池时暂停，手机上从不运行，随时可在顶部菜单或「我的计算」关闭。开启后浏览器会保存一个它自己生成的随机编号、你同意的说明版本和时间、按天的积分和最后完成时间；不发送电脑的其他任何信息，也不与你关联，除非你登录并认领这台设备。登录并认领后，你的积分默认以匿名方式出现在公开贡献榜上（匿名行仅使用按天轮换的临时标识，只计入全站总量、分布与无名榜位）。只有你主动开启「显示我的名字」后，榜单才会公开显示你的显示名（或用户名）、公开主页和账号标识，你可以随时切回匿名。公开署名的榜单成绩及其随时间的变化与全站汇总属于公开社区数据，WFSim 及社区统计工具可用于长期留档、全站分布、增速、分差与个人曲线展示；切回匿名或删除账号后，WFSim 会立即隐藏你的名字并在下一次榜单发布时移除署名，合规的社区统计工具也会在常规同步后停止更新并隐藏你的个人曲线（WFSim 无法代为删除外部已自行保存的副本）。WFSim 也在独立子域 <a href="https://stats.wfsim.app">stats.wfsim.app</a>（与主站登录状态隔离）托管社区统计项目 Sim.DCStat 的只读实例，仅定时采集公开贡献榜，并在你切回匿名后的下一次例行采样中清除对应个人曲线。你的设备列表、按小时算力账本、探索记录和功勋明细始终仅限本人在 WFSim 站内查看，绝不向第三方开放。</li>
<li><b>九九：</b>九九使用你自己选择的 AI 服务和你提供的密钥。你的提问和她为回答而读取的页面内容由你的浏览器直接发给该服务（其中有中国大陆的服务，也有境外的），适用该服务自己的条款，WFSim 看不到。密钥只保存在这个浏览器里；对话和她记住的内容也只在这个浏览器里。WFSim 只统计九九被打开和提问的次数，从不记录内容。她的回答由 AI 生成，并会标明。</li>
<li><b>QQ 机器人：</b>在 QQ 群或私聊里提到 WFSim 的机器人时，QQ 会把这条消息连同发送者和群的 openid 发给 WFSim；每条只保存一天用于回复，然后删除。你询问的裂罅收益也会把裂罅词条和回复位置保存一天。机器人运行在腾讯云广州的服务器上。</li>
<li><b>存储位置：</b>网站、排行榜和账号数据由 Cloudflare 存储在中国大陆以外；注册账号即单独同意这一点。桌面客户端的更新文件由腾讯云上海提供，QQ 机器人运行在广州；除上面写明的内容外，它们不保存关于你的任何信息。</li>
<li><b>未成年人：</b>使用计算器不需要账号，也不收集能识别你的信息。账号面向 14 周岁及以上的用户；未满 14 周岁的，请在父母或监护人同意后再注册。</li>
<li><b>联系：</b><a href="mailto:magenie33@moginlabs.com">magenie33@moginlabs.com</a></li>
<li><b>识别裂罅截图：</b>在「裂罅」页读取的截图只在你的浏览器里识别，不会发出。只有你在识别结果窗口里勾选「把这次识别和修正提交给 WFSim」并点了确定，WFSim 才会收到卡上词条区域的截图、识别出的文字、最初的识别结果和你确认后的结果，用来改进识别，最多保存 365 天。这个选择会在本浏览器记住，随时可以在识别窗口里取消。它不带账号、IP 或任何编号，因此无法追溯到你，发出后也无法撤回。</li>
<li><b>登录后：</b>账号是一个随机编号，最多可绑定 Google、Discord、GitHub、邮箱四种登录方式。每种方式保存：是哪个服务、该服务给你的用户编号、账号页上显示给你看的名字（Google 邮箱、Discord 或 GitHub 用户名、你的邮箱），以及绑定时间。使用邮箱时你会设置一个密码，WFSim 只保存它加盐的慢哈希，无法还原成密码。邮件只在需要验证邮箱时发送（注册、绑定、找回密码），其中的验证码以哈希保存 10 分钟。登录状态以随机令牌的哈希保存（cookie <code>wfsim_session</code>，90 天）。不保存 IP 地址，也不保存第三方返回的访问令牌。WFSim 从不合并两个账号。如果 Discord 是你的登录方式之一，WFSim 会在 WFSim Discord 服务器里给你的 Discord 账号对应的身份组（Verified，以及持有时的 WFSim Member 或 WFSim Patron）；移除 Discord 或删除账号后一天内收回。</li>
<li><b>配装同步：</b>登录后，你保存的配装、场景、搜索方案、裂罅、自定义敌人、战甲、同伴和指挥官配装，以及提醒会随账号保存，每个登录的浏览器看到的都一样。每一项按浏览器保存的样子存放，不含测量结果，并记录最后修改时间。你删除的条目保留 30 天，可在「云同步」页面恢复；之后只留一个删除标记，让每个浏览器都移除它。这些都在你的数据下载里，删除账号时会随账号一起删除；你的浏览器始终保留自己的那份。</li>
<li><b>登录后提交到排行榜：</b>这套配装的计算任务会附上一个由你的账号生成的编号，只有你的账号能对上它，用来保证一个人的配装不会占用超过公平份额的社区算力。配装算完或撤回后这个编号即删除，也不会出现在公开的排行榜和它的备份里。不登录提交的配装不附带任何关于你的信息。</li>
<li><b>功勋：</b>你名下的贡献积分会铸成功勋。WFSim 保存你的功勋余额，以及每一次铸造和使用的记录，只有你自己能看到；公开的只有所有人的合计。</li>
<li><b>通知：</b>WFSim 发给你账号的通知（WFSim 写给你的消息、会员即将到期等）保存 180 天，同时保存你最后一次打开通知的时间；只有你能看到，包含在你的数据下载里，删除账号时一起删除。发给所有人的公告保存到它过期为止。关于账号当前状态的提示（例如某台设备暂停领取计算任务）在你查看时实时得出，不保存。</li>
<li data-ext="privacy-buying-zh"></li>
<li><b>第三方：</b>Cloudflare 提供托管、数据库和验证邮件投递，其投递日志会保留收件地址最多 30 天；Google、Discord、GitHub 仅在你选择用它们登录时参与。不出售任何数据，不用于广告。</li>
<li><b>安全措施：</b>全站 HTTPS；密码、登录令牌和邮件验证码只以哈希保存，密码哈希还用一个不在数据库里的密钥加固，单拿到数据库也无法验证任何猜测；<span data-ext="privacy-card-zh"></span>账号数据放在独立的数据库，与排行榜公开备份的那个分开，只有 WFSim 的运营方能访问；登录接口有频率限制，使用登录 cookie 修改数据时只接受本站的 JSON 请求；已认领的第三方凭据可通过文档列出的接口代表你的账号操作。</li>
<li><b>你的权利：</b>可在账号面板下载你的全部数据、移除任何登录方式（移除最后一种即删除账号）、删除账号。删除需要在 10 分钟内登录过，7 天后才执行，期间登录即可撤销；执行后账号和同步的数据全部删除，它的设备挣得的积分转入不记名字的官方公共池。数据库的时间点历史最多保留 30 天。</li>
</ul>
"""


def ship_legal(flagged: str, slug: str, title: str, description: str, body: str) -> None:
    """A PLAIN PAGE OUTSIDE THE APP: it has to read with no script, and it is the
    page a provider's or a payment network's reviewer opens."""
    style = re.search(r'href="(/asset/style\.[^"]+\.css)"', flagged).group(1)
    put(APP / slug / "index.html", f"""<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title} | WFSim</title>
<meta name="description" content="{description}">
<link rel="canonical" href="{SITE}/{slug}">
<link rel="stylesheet" href="{style}">
<link rel="icon" type="image/svg+xml" href="/logo.svg">
<style>.legal{{max-width:720px;margin:0 auto;padding:32px 16px 64px;line-height:1.6}}
.legal h1{{margin-top:0}}.legal a{{color:var(--accent)}}</style>
</head>
<body>
<main class="legal">
<p><a href="/">WFSim</a> · <a href="/privacy">Privacy</a> · <a href="/terms">Terms</a> · <a href="/reuse">Using and citing WFSim</a> · <a href="/refunds">Refunds</a></p>
{body.strip()}
</main>
</body>
</html>
""")


REUSE_LOCALES: tuple[tuple[str, str, str, str, str, str], ...] = (
    ("en", "en", "en", "docs/creator-use.html",
     "Using, citing and partnering with WFSim",
     "Permissions for creator quotations, third-party integrations, automated access, licensing and sponsorships."),
    ("zh", "zh-Hans", "zh-Hans", "docs/reuse/zh.html",
     "WFSim 使用、引用与合作声明",
     "WFSim 创作者引用、第三方应用与机器人集成、AI 检索、开源/商业授权与品牌赞助边界说明。"),
    ("tc", "zh-Hant", "zh-Hant", "docs/reuse/tc.html",
     "WFSim 使用、引用與合作聲明",
     "WFSim 創作者引用、第三方 App 與機器人整合、AI 檢索、開源／商業授權與品牌贊助邊界說明。"),
    ("ja", "ja", "ja", "docs/reuse/ja.html",
     "WFSim の利用・引用・パートナーシップ方針",
     "クリエイター引用、サードパーティ連携、検索・AI 利用、ライセンスおよびスポンサーシップ方針。"),
    ("ko", "ko", "ko", "docs/reuse/ko.html",
     "WFSim 이용, 인용 및 파트너십 안내",
     "크리에이터 인용, 서드파티 앱·봇 연동, 검색·AI 접근, 라이선스 및 스폰서십 기준 안내."),
    ("pt", "pt-BR", "pt", "docs/reuse/pt.html",
     "Uso, citação e parcerias com o WFSim",
     "Permissões para criadores, apps de terceiros, bots, indexação por IA, licenciamento e patrocínios."),
    ("es", "es", "es", "docs/reuse/es.html",
     "Uso, citación y colaboraciones con WFSim",
     "Permisos para creadores, apps y bots de terceros, indexación por IA, licencias y patrocinios."),
    ("ru", "ru", "ru", "docs/reuse/ru.html",
     "Использование, цитирование и партнёрство с WFSim",
     "Условия цитирования, интеграции приложений и ботов, ИИ-индексации, лицензирования и спонсорства."),
)


def _reuse_html_to_md(body_html: str) -> str:
    """Convert the constrained semantic HTML in `docs/creator-use.html` and `docs/reuse/*.html` to clean markdown."""
    text = body_html.strip()
    text = re.sub(r'<a\s+href="([^"]+)"[^>]*>(.*?)</a>',
                  lambda m: f"[{m.group(2)}]({SITE + m.group(1) if m.group(1).startswith('/') else m.group(1)})",
                  text, flags=re.S)
    text = re.sub(r"<(?:b|strong)>(.*?)</(?:b|strong)>", r"**\1**", text, flags=re.S)
    text = re.sub(r"<em>(.*?)</em>", r"*\1*", text, flags=re.S)
    text = re.sub(r"<code>(.*?)</code>", r"`\1`", text, flags=re.S)
    text = re.sub(r"<h1>(.*?)</h1>\s*", r"# \1\n\n", text, flags=re.S)
    text = re.sub(r"<h2>(.*?)</h2>\s*", r"## \1\n\n", text, flags=re.S)
    text = re.sub(r"<ul>\s*", "", text)
    text = re.sub(r"\s*</ul>\s*", "\n\n", text)
    text = re.sub(r"<li>(.*?)</li>\s*", lambda m: "- " + re.sub(r"\s+", " ", m.group(1)).strip() + "\n", text, flags=re.S)
    text = re.sub(r"<p>(.*?)</p>\s*", lambda m: re.sub(r"\s+", " ", m.group(1)).strip() + "\n\n", text, flags=re.S)
    text = re.sub(r"<[^>]+>", "", text)
    return html_mod.unescape(text).strip() + "\n"


def ship_reuse(flagged: str) -> list[str]:
    """The reuse & partnership policy in all 8 languages (`/reuse` and `/<lang>/reuse`) with `.md` twins."""
    style = re.search(r'href="(/asset/style\.[^"]+\.css)"', flagged).group(1)
    at = lambda code: "/reuse" if code == "en" else f"/{code}/reuse"
    alternates = (
        "".join(f'<link rel="alternate" hreflang="{hfl}" href="{SITE}{at(code)}">\n'
                for code, _hl, hfl, *_ in REUSE_LOCALES)
        + f'<link rel="alternate" hreflang="x-default" href="{SITE}/reuse">\n'
    )
    urls = []
    for code, html_lang, _hfl, src_rel, title, desc in REUSE_LOCALES:
        body = (ROOT / src_rel).read_text(encoding="utf-8").strip()
        home_href = "/" if code == "en" else f"/{code}"
        others = " · ".join(
            f'<a href="{at(c)}" lang="{hl}">{LOCALE_NAMES[c]}</a>'
            for c, hl, *_ in REUSE_LOCALES if c != code
        )
        put(APP / at(code).lstrip("/") / "index.html", f"""<!doctype html>
<html lang="{html_lang}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{html_mod.escape(title)} | WFSim</title>
<meta name="description" content="{html_mod.escape(desc)}">
<link rel="canonical" href="{SITE}{at(code)}">
{alternates}<link rel="alternate" type="text/markdown" href="{at(code)}.md">
<link rel="stylesheet" href="{style}">
<link rel="icon" type="image/svg+xml" href="/logo.svg">
<style>.legal{{max-width:720px;margin:0 auto;padding:32px 16px 64px;line-height:1.6}}
.legal h1{{margin-top:0}}.legal a{{color:var(--accent)}}.legal .lang-bar{{font-size:.92em;opacity:.88}}</style>
</head>
<body>
<main class="legal">
<p><a href="{home_href}">WFSim</a> · <a href="/privacy">Privacy</a> · <a href="/terms">Terms</a> · <a href="{at(code)}">Using and citing WFSim</a> · <a href="/refunds">Refunds</a></p>
<p class="lang-bar">{others}</p>
{body}
</main>
</body>
</html>
""")
        put(APP / f"{at(code).lstrip('/')}.md", _reuse_html_to_md(body))
        urls.append(SITE + at(code))
    return urls


def ship_privacy(flagged: str) -> None:
    ship_legal(flagged, "privacy", "Privacy",
               "What WFSim keeps about a person, with and without an account, and how to remove it.", PRIVACY_BODY)
    # THE BODY IS AN EXTENSION'S, filled in by the site's worker
    # (`worker/ext_documents.js`) so the page still reads with no script.
    ship_legal(flagged, "terms", "Terms", "The terms of service of WFSim.", '<div data-ext="terms"></div>')
    ship_legal(flagged, "refunds", "Refunds", "The refund policy of WFSim.", '<div data-ext="refunds"></div>')

# THE METHOD (`data/concepts.yaml`, docs/AGENT.md §"The method"): English at
# /method, each locale that translates it at /<code>/method, each with its
# markdown twin. A locale's name as its own readers write it, as the app's
# language menu lists it (`10-weapon-search.js`).
LOCALE_NAMES = {"en": "English", "zh": "简体中文", "cn": "简体中文（国服）", "tc": "繁體中文", "pt": "Português", "es": "Español", "ja": "日本語", "ko": "한국어", "ru": "Русский"}
SOURCE = "https://github.com/magenie33/wfsim/blob/main/"


def method_strings(m: dict) -> list[str]:
    """Every string of the method a reader is shown — `Method::strings`, which
    the engine's test holds each locale to the same way."""
    out = [m["title"], m["about"], *m["labels"].values()]
    for c in m["concepts"]:
        out += [c["title"], c["rule"], *c["why"], *c["apply"]]
        out += [e["shows"] for e in c.get("evidence") or ()] + [s["shows"] for s in c.get("see") or ()]
    return out


def method_locales(m: dict) -> dict:
    """code -> tr for English and every locale whose overlay translates the
    method. A LOCALE TRANSLATES IT WHOLE OR NOT AT ALL, rulers included: the
    build stops on a string missing rather than ship a page half in English."""
    out = {"en": lambda s: s}
    want = method_strings(m) + [x for _, name, standard in base_rulers().values() for x in (name, standard) if x]
    for d in sorted(p for p in (ROOT / "data" / "i18n").iterdir() if p.is_dir()):
        ui = {}
        for f in sorted(d.glob("*.yaml")):
            ui.update((yload(f.read_text(encoding="utf-8")) or {}).get("ui") or {})
        if m["about"] not in ui:
            continue
        missing = [s for s in want if s not in ui]
        if missing or d.name not in LOCALE_NAMES:
            sys.exit(f"method: {d.name} translates it but lacks {(missing or ['its LOCALE_NAMES entry'])[:3]}")
        out[d.name] = lambda s, ui=ui: str(ui[s])
    return out


def method_md(m: dict, tr) -> str:
    """The method as markdown: the page's words in the page's order."""
    L = {k: tr(v) for k, v in m["labels"].items()}
    out = f"# {tr(m['title'])}\n\n{tr(m['about'])}\n\n"
    for c in m["concepts"]:
        out += f"## {tr(c['title'])}\n\n**{tr(c['rule'])}**\n\n### {L['why']}\n\n"
        out += "".join(f"- {tr(s)}\n" for s in c["why"]) + f"\n### {L['apply']}\n\n"
        out += "".join(f"- {tr(s)}\n" for s in c["apply"]) + "\n"
        if c.get("evidence"):
            out += f"### {L['evidence']}\n\n" + "".join(
                f"- {L[e['kind']]} · {tr(e['shows'])} [{Path(e['source']).stem}]({SOURCE}{e['source']})\n"
                for e in c["evidence"]) + "\n"
        if c.get("see"):
            out += f"### {L['see']}\n\n" + "".join(
                f"- [{Path(s['source']).name}]({SOURCE}{s['source']}): {tr(s['shows'])}\n" for s in c["see"]) + "\n"
        if c.get("rulers"):
            out += f"### {L['rulers']}\n\n" + "".join(
                f"- **{tr(name)}**" + (f": {tr(standard)}" if standard else "") + "\n"
                for _, name, standard in base_rulers().values()) + f"\n{SITE}/benchmark\n\n"
    return out


def method_html(m: dict, tr) -> str:
    """The page's `<main>`: the same words as `method_md`, as html."""
    e = html_mod.escape
    L = {k: tr(v) for k, v in m["labels"].items()}
    li = lambda xs: "<ul>" + "".join(f"<li>{x}</li>" for x in xs) + "</ul>\n"
    out = f"<h1>{e(tr(m['title']))}</h1>\n<p>{e(tr(m['about']))}</p>\n"
    for c in m["concepts"]:
        out += (f'<section id="{c["id"]}">\n<h2>{e(tr(c["title"]))}</h2>\n<p><b>{e(tr(c["rule"]))}</b></p>\n'
                f"<h3>{e(L['why'])}</h3>\n" + li(e(tr(s)) for s in c["why"])
                + f"<h3>{e(L['apply'])}</h3>\n" + li(e(tr(s)) for s in c["apply"]))
        if c.get("evidence"):
            out += f"<h3>{e(L['evidence'])}</h3>\n" + li(
                f"{e(L[x['kind']])} · {e(tr(x['shows']))} "
                f'<a href="{SOURCE}{x["source"]}">{e(Path(x["source"]).stem)}</a>' for x in c["evidence"])
        if c.get("see"):
            out += f"<h3>{e(L['see'])}</h3>\n" + li(
                f'<a href="{SOURCE}{s["source"]}">{e(Path(s["source"]).name)}</a>: {e(tr(s["shows"]))}' for s in c["see"])
        if c.get("rulers"):
            out += f"<h3>{e(L['rulers'])}</h3>\n" + li(
                f"<b>{e(tr(name))}</b>" + (f": {e(tr(standard))}" if standard else "")
                for _, name, standard in base_rulers().values()) + '<p><a href="/benchmark">/benchmark</a></p>\n'
        out += "</section>\n"
    return out


def ship_method(flagged: str, release: str) -> list[str]:
    """The method's pages and twins, one per language, and their urls — a plain page outside the
    app like `ship_legal`, because the readers it is for run no script."""
    m = yload((ROOT / "data" / "concepts.yaml").read_text(encoding="utf-8"))
    style = re.search(r'href="(/asset/style\.[^"]+\.css)"', flagged).group(1)
    tongues = method_locales(m)
    at = lambda code: "/method" if code == "en" else f"/{code}/method"
    alternates = "".join(f'<link rel="alternate" hreflang="{c}" href="{SITE}{at(c)}">\n' for c in tongues)
    for code, tr in tongues.items():
        others = " · ".join(f'<a href="{at(c)}" lang="{c}">{LOCALE_NAMES[c]}</a>' for c in tongues if c != code)
        put(APP / at(code).lstrip("/") / "index.html", f"""<!doctype html>
<html lang="{code}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{html_mod.escape(tr(m['title']))} | WFSim</title>
<meta name="description" content="{html_mod.escape(tr(m['about']))}">
<link rel="canonical" href="{SITE}{at(code)}">
{alternates}<link rel="alternate" type="text/markdown" href="{at(code)}.md">
<link rel="stylesheet" href="{style}">
<link rel="icon" type="image/svg+xml" href="/logo.svg">
<style>.legal{{max-width:720px;margin:0 auto;padding:32px 16px 64px;line-height:1.6}}
.legal h1{{margin-top:0}}.legal a{{color:var(--accent)}}</style>
</head>
<body>
<main class="legal">
<p><a href="/">WFSim</a>{' · ' + others if others else ''}</p>
{method_html(m, tr)}
<p><a href="/support#usage">{html_mod.escape(tr("Usage statistics"))}</a></p></main>
{mechanics_site.article_usage_tag(code, "method", release)}
</body>
</html>
""")
        put(APP / f"{at(code).lstrip('/')}.md", method_md(m, tr))
    return [SITE + at(c) for c in tongues]


def ship_agent_files(by_slot: dict, mechanics_entries: list[dict] = (),
                     frame_specs: list = (), companion_specs: list = ()) -> None:
    """The site as an agent reads it: markdown twins of the home page, weapons,
    warframes and companions, `/llms.txt`, and `/.well-known/` discovery files."""
    def entry(s):
        return f"- [{s['name']}]({SITE}{wiki_path(s)}.md): {weapon_facts(s)}\n"

    roster_md = "".join(f"\n## {slot.title()} ({len(by_slot[slot])})\n\n"
                        + "".join(entry(s) for s in by_slot[slot])
                        for slot in sorted(by_slot))
    put(APP / "weapons.md", f"# All {len(roster())} Warframe weapons in WFSim\n\n"
        f"Each links to its page as markdown; drop `.md` for the calculator.\n{roster_md}")
    if frame_specs:
        wf_lines = "".join(
            f"- [{n}]({SITE}{p}): {', '.join(st)}"
            + (f" · Abilities: {', '.join(ab)}" if ab else "") + "\n"
            for n, p, st, ab in frame_specs
        )
        put(APP / "warframes.md", f"# All {len(frame_specs)} Warframes in WFSim\n\n{wf_lines}")
    if companion_specs:
        comp_lines = "".join(
            f"- [{n}]({SITE}{p}): {k}"
            + (f" · {', '.join(st)}" if st else "")
            + (f" ({' · '.join(dict.fromkeys(lc.values()))})" if lc else "") + "\n"
            for n, p, k, st, lc in companion_specs
        )
        put(APP / "companions.md", f"# All {len(companion_specs)} Companions in WFSim\n\n{comp_lines}")
    mech_md = "".join(
        f"- [{m['title']}]({m['md_url']}): {m['description']}\n"
        for m in mechanics_entries
    )
    mech_locs = (
        "- Localized mechanics indexes (same calibrated formulas, interactive simulators & `.md` twins): "
        + ", ".join(f"[{LOCALE_NAMES[c]}]({SITE}/{c}/mechanics.md)" for c, _, _ in SEO_LOCALES)
        + "\n"
        if mechanics_entries
        else ""
    )
    mech_section = f"\n## Mechanics\n\n{mech_md}{mech_locs}" if mech_md else ""
    lang_section = (
        "\n## Languages\n\n"
        "WFSim serves native localized pages in 8 languages (official DE game terminology): "
        + ", ".join([f"[English]({SITE}/)"] + [f"[{LOCALE_NAMES[c]}]({SITE}/{c})" for c, _, _ in SEO_LOCALES])
        + ".\n"
    )
    why_section = (
        "\n## How WFSim differs from static DPS calculators\n\n"
        "- Full 3D spatial combat simulation (time-stepped projectiles, beams, melee swings, AoE, armor/shield/overguard strips, status DoT stacks, galvanized/arcane ramp-up and enemy death/respawn) instead of static paper-DPS formulas.\n"
        "- Every combat formula cites its source and golden tests are calibrated against real in-game measurements.\n"
        "- Built-in browser WASM optimizer searches mods, arcanes, Incarnon evolutions, valence elements and Rivens under exact benchmark fights.\n"
    )
    links = (f"- [Mechanics reference]({SITE}/mechanics.md): calibrated Warframe damage, status, and weapon mechanics\n"
             f"- [Method]({SITE}/method.md): how WFSim judges a build, and the in-game readings behind each rule\n"
             f"- [MCP server]({MCP_URL}): these lookups as tools, read-only, no sign-in\n"
             f"- [All weapons]({SITE}/weapons.md): every weapon WFSim models, by slot\n"
             f"- [All Warframes]({SITE}/warframes.md): every Warframe builder page ({len(frame_specs)} frames)\n"
             f"- [All companions]({SITE}/companions.md): every companion host builder page ({len(companion_specs)} companions)\n"
             f"- [Using and citing WFSim]({SITE}/reuse): creator quotations, third-party integrations, AI indexing, licensing and sponsorships (8 languages: "
             + ", ".join(f"[{LOCALE_NAMES[c]}]({SITE}/{c}/reuse)" for c, _, _ in SEO_LOCALES) + ")\n"
             f"- [Weapon lookup skill]({SITE}/.well-known/agent-skills/{SKILL_NAME}/SKILL.md): "
             "how to read a weapon's page and the board\n"
             f"- [Published board catalog]({BOARD_CATALOG}): ranks and revisions by weapon and ruler\n"
             "- [Source code](https://github.com/magenie33/wfsim): the engine, the game "
             "data and the measurements behind the golden tests\n")
    put(APP / "index.md", f"# WFSim\n\n{agent_summary()}\n\nCalculator: {SITE}/\n\n{links}{why_section}{lang_section}{mech_section}")
    put(APP / "llms.txt", f"# WFSim\n\n> {agent_summary()}\n\n## Start here\n\n{links}"
        f"{why_section}{lang_section}{mech_section}\n## Weapons\n\n" + "".join(entry(s) for s in roster()))

    wk = APP / ".well-known"
    skill = skill_md()
    put(wk / "agent-skills" / SKILL_NAME / "SKILL.md", skill)
    digest = hashlib.sha256(skill.encode("utf-8")).hexdigest()
    put(wk / "agent-skills" / "index.json", json.dumps({
        "$schema": "https://schemas.agentskills.io/discovery/0.2.0/schema.json",
        "skills": [{
            "name": SKILL_NAME,
            "type": "skill-md",
            "description": "Look up a Warframe weapon's stats and its best measured "
                           "riven-free builds on WFSim.",
            "url": f"/.well-known/agent-skills/{SKILL_NAME}/SKILL.md",
            "digest": f"sha256:{digest}",
        }],
    }, indent=2) + "\n")
    # THE SERVER CARD states what `mcp/index.js` answers to `initialize` and
    # `tools/list`, from the same table; its version is the engine it bundles.
    card = f"{SITE}/.well-known/mcp/server-card.json"
    engine = (ROOT / "mcp" / "engine.js").read_text(encoding="utf-8")
    put(wk / "mcp" / "server-card.json", json.dumps({
        "serverInfo": {"name": "wfsim", "title": "WFSim",
                       "version": re.search(r'ENGINE_DIGEST = "(\w+)"', engine).group(1)},
        "description": headless()["about"],
        "transport": {"type": "streamable-http", "endpoint": MCP_URL},
        "capabilities": {"tools": {"listChanged": False}},
        "authentication": {"required": False},
        "tools": [{"name": t["name"], "title": t["id"], "description": t["description"],
                   "inputSchema": t["inputSchema"]} for t in headless()["tools"]],
    }, indent=2, ensure_ascii=False) + "\n")
    # THE A2A AGENT CARD, as `mcp/a2a.js` serves it at the endpoint's own host.
    # Its version is the engine as written NOW, like the server card's: the
    # dump may predate this build's `mcp/engine.js`.
    put(wk / "agent-card.json", json.dumps({
        **headless()["agent_card"],
        "version": re.search(r'ENGINE_DIGEST = "(\w+)"', engine).group(1),
    }, indent=2, ensure_ascii=False) + "\n")
    skill_url = f"{SITE}/.well-known/agent-skills/{SKILL_NAME}/SKILL.md"
    # THE AI CATALOG (ARD, ai-catalog 1.0): every agent-facing document above,
    # each entry by the url it is already served at, so the catalog states
    # nothing those documents do not.
    host = SITE.split("://", 1)[1]
    put(wk / "ai-catalog.json", json.dumps({
        "specVersion": "1.0",
        "host": {"displayName": "WFSim", "identifier": f"did:web:{host}"},
        "entries": [
            {"identifier": f"urn:air:{host}:mcp:wfsim", "displayName": "WFSim MCP server",
             "type": "application/mcp-server-card+json", "url": card,
             "representativeQueries": ["best measured build for Soma Prime without a riven",
                                       "find mods, arcanes, evolutions and modes for Torid",
                                       "validate a Warframe build or riven and get a WFSim calculator link",
                                       "stats panel for a Warframe weapon build",
                                       "save this build to my WFSim account"]},
            {"identifier": f"urn:air:{host}:a2a:wfsim", "displayName": "WFSim A2A agent",
             "type": "application/a2a-agent-card+json", "url": f"{SITE}/.well-known/agent-card.json",
             "representativeQueries": ["Warframe weapon leaderboard by benchmark fight",
                                       "what does this Warframe build do to its stats",
                                       "look up a Warframe weapon"]},
            {"identifier": f"urn:air:{host}:skill:{SKILL_NAME}", "displayName": "WFSim weapon builds",
             "type": "application/agent-skills+md", "url": skill_url,
             "representativeQueries": ["how strong is this Warframe weapon",
                                       "quote a WFSim score with its ruler",
                                       "link a reader to a build in the calculator"]},
            {"identifier": f"urn:air:{host}:doc:mechanics", "displayName": "WFSim mechanics reference",
             "type": "text/markdown", "url": f"{SITE}/mechanics.md",
             "representativeQueries": [q for m in mechanics_entries for q in m.get("queries", [])][:4]
             or ["how do Warframe beam weapons calculate ramp-up",
                 "how does Warframe Magnetic break damage work"]},
            *[{"identifier": f"urn:air:{host}:doc:mechanics-{m['slug']}",
               "displayName": m["title"],
               "type": "text/markdown", "url": m["md_url"],
               "representativeQueries": (m.get("queries") or [m["title"], m["description"]])[:5]}
              for m in mechanics_entries],
        ],
    }, indent=2) + "\n")
    # RFC 9727: the public read APIs — the MCP server, the A2A agent and the published board.
    put(wk / "api-catalog", json.dumps({"linkset": [
        {"anchor": f"{SITE}/.well-known/api-catalog",
         "item": [{"href": MCP_URL}, {"href": A2A_URL},
                  {"href": BOARD_CATALOG, "type": "application/json"}]},
        {"anchor": A2A_URL,
         "service-desc": [{"href": f"{SITE}/.well-known/agent-card.json", "type": "application/json"}]},
        {"anchor": MCP_URL,
         "service-desc": [{"href": card, "type": "application/json"}],
         "service-doc": [{"href": skill_url, "type": "text/markdown"}]},
        {"anchor": BOARD_CATALOG,
         "service-doc": [{"href": skill_url, "type": "text/markdown"}]},
    ]}, indent=2) + "\n")


WROTE = [0, 0]  # [written, already current]


def put(path, text: str) -> None:
    """Write `text` to `path`, but only if that is not already what is there.

    A BUILD THAT CHANGES NOTHING SHOULD COST NOTHING. This rewrites 387
    prerendered pages every run, and since the build stamp became a digest of
    the served sources those pages are byte-identical whenever `app.js` and
    `index.html` have not moved — so the run spent eighteen seconds producing
    files it already had, and touched every one of their mtimes doing it.

    COMPARED ON CONTENT, never on a timestamp: an mtime is a claim about when,
    and the question is whether the bytes differ. Reading a file back is cheaper
    than writing it, and far cheaper than what a spurious rewrite costs
    everything that watches this tree.
    """
    path.parent.mkdir(parents=True, exist_ok=True)
    try:
        if path.read_text(encoding="utf-8") == text:
            WROTE[1] += 1
            return
    except (OSError, UnicodeDecodeError):
        pass
    path.write_text(text, encoding="utf-8", newline="\n")
    WROTE[0] += 1


def run(*cmd: str) -> None:
    print("+", " ".join(cmd))
    subprocess.run(cmd, cwd=ROOT, check=True)


def check_data_parses() -> None:
    """EVERY `data/` YAML MUST PARSE, before any of it is compiled into a wasm.

    The engine embeds `data/` at COMPILE TIME and reads most of it LAZILY, so a
    malformed file is not a build error — it is a panic the first time something
    asks for it. Inside a Web Worker that panic settles nothing: the promise the
    page is awaiting never resolves, no exception reaches the console, and the
    app simply stops half-booted with a populated `META` and an empty weapon
    list. That is the least debuggable failure this project can produce, and it
    shipped once (2026-08-18: an unescaped double quote inside a double-quoted
    zh string, which `cargo test` catches and this script did not).

    `cargo test` DOES catch it — `data::i18n::locales()` panics on a parse error
    and a test calls it — so this is not a second source of truth. It is the
    gate on the path that does not run tests: `python scripts/build_site_app.py`
    is what turns data into something a browser loads, and it had no reason to
    look at the data at all.
    """
    try:
        import yaml
    except ImportError:                       # pragma: no cover - dev machines have it
        print("(pyyaml not installed — skipping the data parse check)")
        return
    bad: list[str] = []
    for f in sorted(Path("data").rglob("*.yaml")):
        try:
            yload(f.read_text(encoding="utf-8"))
        except Exception as e:                # noqa: BLE001 - report every one
            bad.append(f"{f}: {str(e).splitlines()[0]}")
    if bad:
        raise SystemExit(
            "data/ does not parse — refusing to build a site around it:\n  "
            + "\n  ".join(bad)
        )


def build_stamp() -> str:
    """The commit this `site/` was generated from, plus WHAT was generated.

    The commit alone is not enough: `site/` is generated from a WORKING TREE,
    which may carry changes that are not in any commit. A `+` marks a dirty
    tree, and the digest after it is what tells two builds of one commit apart.

    IT IS A CONTENT HASH AND NOT A CLOCK, and the difference is not cosmetic.
    `checkBuildMatches` compares this value in the HTML against the one compiled
    into `app.js`, to catch a cached page paired with a newer script — so the
    question it has to answer is "is this the same script", and a timestamp
    answers "was this the same minute". Two builds of identical sources got
    different stamps, which
      1. rewrote all 386 prerendered pages on every run, changing one line in
         each and burying every real diff in the noise; and
      2. sent a reader holding the older HTML through a needless forced reload
         against a byte-identical script.
    A digest of the sources the guard is ABOUT changes exactly when the guard
    needs to fire, and not once otherwise.

    CACHED, because it is substituted in two places — the HTML and `app.js` —
    and those two must be one value. They were two calls to a function reading
    the clock, so a build that crossed a minute boundary between them shipped a
    page and a script that disagreed BY CONSTRUCTION: every visitor would be
    told the page was stale, reload, and be told again.
    """
    import hashlib
    import subprocess

    def git(*a: str) -> str:
        try:
            return subprocess.run(
                ("git", *a), capture_output=True, text=True, check=True
            ).stdout.strip()
        except Exception:
            return ""

    # THE SOURCES THE GUARD IS ABOUT: the script and the markup it expects.
    # `STATIC`, never `APP` — the copies under `site/` already carry a
    # substituted `BUILD_ID`, so hashing those would hash the answer into the
    # question and give a value that moved every run for no reason.
    h = hashlib.sha256()
    h.update(app_source().encode("utf-8"))
    h.update((STATIC / "index.html").read_bytes())
    return h.hexdigest()[:8]


def build_sha() -> str:
    """WHICH COMMIT this `site/` was generated from, for a human to quote.

    NOT PART OF THE STAMP the pages carry, and that is the whole point: it moves
    on every commit, including the ones that touch nothing a page serves, so
    putting it in the HTML rewrote all 386 prerendered pages every time anybody
    committed anything. It goes into `app.js` alone, and the footer is drawn
    from both at boot.
    """
    import subprocess

    def git(*a: str) -> str:
        try:
            return subprocess.run(
                ("git", *a), capture_output=True, text=True, check=True
            ).stdout.strip()
        except Exception:
            return ""

    sha = git("rev-parse", "--short=8", "HEAD") or "nogit"
    # A DIRTY TREE, ALWAYS. `site/` is written before this is asked, so the
    # build has already dirtied the tree it is measuring — the marker says
    # "generated from a working tree", which is true of every build there is.
    dirty = "+" if git("status", "--porcelain") else ""
    return f"{sha}{dirty}"


_STAMP: "str | None" = None


def stamp_once() -> str:
    """[`build_stamp`], computed once per run — see its CACHED paragraph."""
    global _STAMP
    if _STAMP is None:
        _STAMP = build_stamp()
    return _STAMP


def project_facts() -> dict:
    """What this repository holds, counted at build time.

    `/support` states counts rather than adjectives, and a figure somebody has
    to remember to update is a figure that is wrong within a week.

    Only what the page cannot count for itself is here: the roster is `META`,
    the pools are `META.mod_pools`, the board is `BOARD`. What is left is the
    repository around the shipped data — its tests, its browser checks, and how
    long this has been going.

    Every figure is one a reader can check against the public repository —
    including the measurements, which are one tracked file each under
    `docs/measurements/`. A count that cannot be taken is omitted rather than
    guessed, and the page drops any figure that is missing.
    """

    def git(*a: str) -> str:
        try:
            return subprocess.run(
                ("git", *a), capture_output=True, text=True, check=True
            ).stdout.strip()
        except Exception:
            return ""

    facts: dict = {}
    # Tracked files only: `target/` carries vendored sources whose tests are
    # not this project's.
    tests = 0
    for rel in git("ls-files", "*.rs").splitlines():
        try:
            tests += (ROOT / rel).read_text(encoding="utf-8", errors="ignore").count("#[test]")
        except OSError:
            pass
    if tests:
        facts["rust_tests"] = tests
    checks = len(list((ROOT / "scripts").glob("check_*.mjs")))
    if checks:
        facts["browser_checks"] = checks
    # ONE WRITE-UP PER MEASUREMENT, and the M-number is the citation
    # (docs/MEASUREMENTS.md §The index) — so the file count IS the count of
    # in-game measurements, and a reader can take it themselves.
    measurements = len(git("ls-files", "docs/measurements/M*.md").splitlines())
    if measurements:
        facts["measurements"] = measurements
    commits = git("rev-list", "--count", "HEAD")
    if commits.isdigit():
        facts["commits"] = int(commits)
    first = git("log", "--reverse", "--format=%ad", "--date=short")
    if first:
        facts["first_commit_day"] = first.splitlines()[0]
    return facts


def freeze_share_order() -> None:
    """APPEND WHAT IS NEW TO THE SHARE MANIFEST.

    A share link names a mod, an arcane, an evolution or a riven stat by its
    INDEX in `data/share_order.yaml`. An id that is not in it still travels —
    spelled out, in an older and longer form — so forgetting to freeze one
    costs every link that carries it and breaks nothing, which is the kind of
    mistake nobody finds. Running the generator HERE is what makes forgetting
    impossible: it only ever appends, and the ratchet in `engine::data::share_order`
    refuses anything else.

    BEFORE THE CARGO BUILD, because `data/` is embedded at COMPILE TIME: a
    manifest appended to after it would ship stale in the wasm that reads it.

    The generator REFUSES a manifest somebody edited by hand rather than
    rebuilding it, and that refusal is a rule rather than a crash — so it is
    reported as one instead of as this script's traceback.
    """
    gen = ROOT / "scripts" / "gen_share_order.py"
    print("+", sys.executable, str(gen))
    if subprocess.run((sys.executable, str(gen)), cwd=ROOT).returncode:
        sys.exit("share manifest: see above")


def main() -> None:
    check_data_parses()
    freeze_share_order()
    print("+", " ".join(data_packs.WASM_BUILD))
    packs_dir = data_packs.build_wasm(data_packs.build_env())
    APP.mkdir(parents=True, exist_ok=True)
    # BINDGEN AND THE SIZE PASS ARE SKIPPED WHEN THE MODULE DID NOT MOVE.
    #
    # `wasm-opt -Oz` is TWENTY-ONE SECONDS of a forty-five second build, and
    # `cargo` is incremental: a run that changed only `app.js` returns in a
    # tenth of a second with a byte-identical `wfsim_wasm.wasm`, and this then
    # spent twenty-one more producing an output it already had.
    #
    # GATED ON THE INPUT'S DIGEST, never on an mtime. Cargo may rewrite the file
    # whether or not its contents changed, so a timestamp answers "was it built
    # again" where the question is "is it the same module".
    #
    # THE STAMP LIVES UNDER `target/`, which is not committed — so a fresh clone
    # has no stamp and does the full pass, and the only direction this can be
    # wrong in is doing the work unnecessarily.
    bg = WASM_PKG / "wfsim_wasm_bg.wasm"
    stamp = ROOT / "target" / ".wasm-opt-stamp"
    want = hashlib.sha256(WASM.read_bytes()).hexdigest()
    have = stamp.read_text(encoding="utf-8").strip() if stamp.exists() else ""
    if want == have and bg.exists():
        print(f"+ wasm unchanged ({want[:8]}) — bindgen and wasm-opt skipped")
    else:
        run("wasm-bindgen", str(WASM), "--target", "no-modules", "--no-typescript",
            "--out-dir", str(WASM_PKG))
        # Optional size pass — the app works without it.
        if shutil.which("wasm-opt"):
            run("wasm-opt", "-Oz", "-o", str(bg), str(bg))
        else:
            print("(wasm-opt not found — skipping the size pass)")
        # WRITTEN LAST, so a run that dies half way leaves no stamp claiming an
        # output it never produced.
        stamp.parent.mkdir(parents=True, exist_ok=True)
        stamp.write_text(want, encoding="utf-8")

    pkg = ship_wasm_pkg(packs_dir)
    ship_mcp_engine(pkg)
    release = release_id()

    (APP / "app.js").write_bytes(app_source().encode("utf-8"))
    for name in ("style.css", "worker.js", "page_cache.js", "logo.svg", "nona.svg"):
        shutil.copy2(STATIC / name, APP / name)
    shutil.copytree(STATIC / "pol", APP / "pol", dirs_exist_ok=True)
    shutil.copytree(STATIC / "partners", APP / "partners", dirs_exist_ok=True)

    # THE WORKER LEARNS THE HASHED NAMES. The dev server keeps the plain ones,
    # where there is no cache to be wrong about and no build step to rename.
    # ABSOLUTE, because the worker does not stay at the root: `publish_hashed`
    # moves it under `asset/`, where a relative `pkg/…` resolves to
    # `/asset/pkg/…` and 404s. The dev server keeps the relative form and the
    # plain names, and there the worker IS at the root.
    worker = (APP / "worker.js").read_text(encoding="utf-8")
    named = worker.replace("pkg/wfsim_wasm.js", f"/pkg/{pkg['glue']}")
    if named == worker:
        sys.exit("worker.js: pkg/wfsim_wasm.js not found — the glue would 404")
    (APP / "worker.js").write_text(named, encoding="utf-8", newline=chr(10))

    html = (STATIC / "index.html").read_text(encoding="utf-8")
    # BEFORE ANYTHING READS IT, because every page below is this string.
    # The anchors the steps after this look for are TAGS, and each one
    # exits on not finding its own — so a strip that ate one is caught here
    # rather than published.
    lean = strip_comments(html)
    if len(lean) == len(html):
        sys.exit("index.html: no comment stripped — the shell ships them to every page")
    print(f"shell: {(len(html) - len(lean)) // 1024} KB of comment stripped, "
          f"per page, over {len(html) // 1024} KB")
    html = lean
    flagged = re.sub(
        r"(\s*)(<script src=\"/app\.js\"></script>)",
        r"\1<script>window.WFSIM_WASM = true;</script>\1\2",
        html,
        count=1,
    )
    if flagged == html:
        sys.exit("index.html: <script src=\"app.js\"> anchor not found — flag not injected")

    # WHICH BUILD THIS IS, stamped into the footer.
    #
    # A fix that is deployed and a fix that is on the reader's screen are two
    # different things, and without a version on the page neither side of a bug
    # report can tell them apart: "still broken" and "still holding the old
    # file" read identically. The dev server ships the placeholder, which is
    # the right answer
    # there — a page saying `dev` is not a deployed build.
    stamped = flagged.replace(
        '<span class="build-stamp" id="build-stamp" title="which build this page is">dev</span>',
        f'<span class="build-stamp" id="build-stamp" '
        f'title="which build this page is">{stamp_once()}</span>',
    )
    if stamped == flagged:
        sys.exit("index.html: build-stamp placeholder not found")
    flagged = stamped
    # …AND THE SAME STAMP IN app.js, so the two can check they are one build.
    # They are separate files with separate caches, and a browser holding an old
    # page with a new script looks for markup that page never had — which is
    # what an iPhone reported on 2026-08-21 (`renderOpt` on `#opt-modes-sect`,
    # an element added ten days earlier). `checkBuildMatches` is the reader.
    app_js = (APP / "app.js").read_text(encoding="utf-8")
    marked = app_js.replace('const BUILD_ID = "dev";',
                            f'const BUILD_ID = "{stamp_once()}";', 1)
    if marked == app_js:
        sys.exit("app.js: BUILD_ID placeholder not found")
    # …AND WHAT THE REPOSITORY HOLDS, for the one page that asks for something.
    # Same rule as the stamp: the dev server keeps the placeholder, because a
    # page that was not generated from a working tree has nothing to count.
    shaed = marked.replace('const BUILD_SHA = "dev";',
                           f'const BUILD_SHA = "{build_sha()}";', 1)
    if shaed == marked:
        sys.exit("app.js: BUILD_SHA placeholder not found")
    counted = shaed.replace("const PROJECT_FACTS = null;",
                             f"const PROJECT_FACTS = {json.dumps(project_facts())};", 1)
    if counted == marked:
        sys.exit("app.js: PROJECT_FACTS placeholder not found")
    # …AND WHICH RELEASE, which is the one identifier every client prints and
    # the only one that is comparable ACROSS shells — docs/DISTRIBUTION.md.
    released = counted.replace('const RELEASE_ID = "dev";',
                               f'const RELEASE_ID = "{release}";', 1)
    if released == counted:
        sys.exit("app.js: RELEASE_ID placeholder not found")
    # …AND WHICH ENGINE, which a result records so two can be compared run by run.
    engined = released.replace('const ENGINE_ID = "dev";',
                               f'const ENGINE_ID = "{engine_id()}";', 1)
    if engined == released:
        sys.exit("app.js: ENGINE_ID placeholder not found")
    # …AND THE MODULE, which the PAGE downloads once for every worker
    # (06-transport.js `spawnEngine`), with its size for the boot screen.
    size = sum((APP / "pkg" / n).stat().st_size for n in (pkg["wasm"], *page_packs(pkg)))
    for old, new in (('const ENGINE_WASM = "/pkg/wfsim_wasm_bg.wasm";',
                      f'const ENGINE_WASM = "/pkg/{pkg["wasm"]}";'),
                     ("const ENGINE_WASM_BYTES = 0;", f"const ENGINE_WASM_BYTES = {size};"),
                     ("const ENGINE_PACKS = [];",
                      f"const ENGINE_PACKS = {json.dumps(['/pkg/' + n for n in page_packs(pkg)])};"),
                     ("const ENGINE_VIEWS = {};",
                      f"const ENGINE_VIEWS = {json.dumps({k: '/pkg/' + v for k, v in pkg['views'].items()})};")):
        if old not in engined:
            sys.exit(f"app.js: `{old}` not found — the engine would 404 or show no total")
        engined = engined.replace(old, new, 1)
    (APP / "app.js").write_text(engined, encoding="utf-8", newline=chr(10))
    # …AND THE PAGE'S PRELOAD names the same module, or the page downloads two.
    preload = quote_attr("/pkg/wfsim_wasm_bg.wasm")
    if preload not in flagged:
        sys.exit("index.html: the engine's preload not found — the module would download after app.js")
    flagged = flagged.replace(preload, quote_attr(f"/pkg/{pkg['wasm']}"))
    # …AND ITS PACKS, each a preload of its own beside the module's.
    line = next(l for l in flagged.split("\n") if quote_attr(f"/pkg/{pkg['wasm']}") in l)
    views = [line.replace(f"/pkg/{pkg['wasm']}", f"/pkg/{pkg['views']['/api/meta']}")]
    engine = [line, *[line.replace(f"/pkg/{pkg['wasm']}", f"/pkg/{n}") for n in page_packs(pkg)]]
    flagged = flagged.replace(line, "\n".join([*views, '<template id="engine-preloads">', *engine, '</template>',
        r"""<script>
          window.__wfsimDeferEngine = /^(?:\/(?:zh|tc|ja|ko|pt|es|ru))?\/(?:weapons|warframes|companions)\/[^/]+(?:\/(?:build-library|benchmark))?\/?$/.test(location.pathname);
          const preloads = document.getElementById("engine-preloads");
          if (!window.__wfsimDeferEngine) document.head.append(preloads.content);
          preloads.remove();
        </script>"""]), 1)
    # …AND ONLY NOW ARE THE THREE FINAL. Every substitution above rewrites the
    # bytes, so a digest taken before any of them would name a file that is no
    # longer what was hashed.
    flagged = publish_hashed(flagged)
    # THE HOME PAGE IS ITS OWN ROUTE and does not go through `shell` — it keeps
    # the shell's description and canonical as written. It still owes the
    # one-<h1> rule: `Benchmark` is a section of this page, not its subject.
    home_title = html_mod.escape("WFSim — Warframe Builder, Simulator & Optimizer")
    home_desc = html_mod.escape(
        "Every hit counts. Simulate Warframe builds against real enemies — "
        "compare real KPM & DPS and optimize loadouts, calibrated in-game.",
        quote=True,
    )
    home = flagged
    if '<link rel="canonical" href="https://wfsim.app/" />' not in home:
        sys.exit("index.html: canonical link not found — the home page head was not updated")
    home = home.replace(
        '<link rel="canonical" href="https://wfsim.app/" />',
        f'<link rel="canonical" href="https://wfsim.app/" />\n{hreflang_links("/")}',
        1,
    )
    home = re.sub(r"<title>[^<]*</title>", f"<title>{home_title}</title>", home, count=1)
    home = re.sub(r'<meta property="og:title" content="[^"]*" />',
                  f'<meta property="og:title" content="{home_title}" />', home, count=1)
    home = re.sub(r'<meta name="description" content="[^"]*" />',
                  f'<meta name="description" content="{home_desc}" />', home, count=1)
    home = re.sub(r'<meta property="og:description" content="[^"]*" />',
                  f'<meta property="og:description" content="{home_desc}" />', home, count=1)
    (APP / "index.html").write_text(one_h1(home, "h-home"),
                                    encoding="utf-8", newline="\n")
    ship_edge_config()
    ship_art()
    ship_pinned("ocr", "25-riven-ocr.js")
    ship_pinned("lib", "73-compute.js")
    board_files()
    prerender(flagged, APP / "pkg" / pkg["views"]["/api/meta"], release)
    ship_share_names()

    # WHAT THIS RELEASE IS, served beside the files it names. A mirror is asked
    # this file and nothing else to answer "are you current" — see
    # `scripts/check_mirrors.py` — and the board's worker reads `engine` from it
    # to hand compute orders to this engine alone (worker/verify.js).
    # …AND WHICH PROTOCOLS THE WORKER SERVES, so a client that reads nothing else
    # learns a newer one exists (docs/CLIENTS.md §Changelog).
    protocol, served = protocols_served()
    (APP / "release.json").write_text(
        json.dumps({"release": release, "commit": build_sha(), "wasm": pkg["digest"], "packs": pkg["packs"],
                    "data": data_id(pkg), "data_format": DATA_FORMAT,
                    "engine": engine_id(), "accepted": accepted_engines(engine_id()),
                    "protocol": protocol, "protocols_served": served},
                   separators=(",", ":"), sort_keys=True),
        encoding="utf-8", newline="\n")

    ship_native_engine(pkg)

    size = (APP / "pkg" / pkg["wasm"]).stat().st_size
    print(f"site/ ready — release {release}, wasm {size / 1e6:.1f} MB")


def board_files() -> None:
    """`--board-files`: the board directory made the roster's shape and stamped,
    and nothing else built.

    A BUILT site/ IS LAID WITHOUT ITS BOARD (the bots own it), so a weapon the
    roster gained has no file in the checkout it lands in and one it lost keeps
    its file. `ship.py --built` and CI's checks lay the build and then run this,
    the same two steps a full build ends with.
    """
    guard_board_files()
    run(sys.executable, str(ROOT / "scripts" / "board_meta.py"))


if __name__ == "__main__":
    if sys.argv[1:] == ["--check-inputs"]:
        checked_art()
        checked_pins("ocr", "25-riven-ocr.js")
        checked_pins("lib", "73-compute.js")
        print("build inputs: art and pinned dependencies are usable")
        sys.exit(0)
    # A DEPLOY MUST NOT TAKE A HALF-WRITTEN site/ (scripts/checkout_lock.py).
    import checkout_lock
    with checkout_lock.hold("build_site_app.py"):
        board_files() if sys.argv[1:] == ["--board-files"] else main()
