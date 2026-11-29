#!/usr/bin/env python3
"""Render docs/mechanics/ into static HTML pages and markdown twins for site/."""

from __future__ import annotations

import html as html_mod
import json
import re
from pathlib import Path
from typing import Callable
from urllib.parse import quote

import yaml

YAML_LOADER = getattr(yaml, "CSafeLoader", yaml.SafeLoader)

# Common English words that collide with weapon names in general prose.
EN_SKIP = frozenset({
    "Bo", "Fang", "Gaze", "Heat", "Jaw", "Mire", "Pox", "Seer", "Viper",
    "Flux", "Sonic", "Dual", "Twin", "Prime", "Wraith", "Vandal", "Prisma",
    "Kuva", "Tenet", "Coda", "Arca", "Dex", "Sancti", "Secura", "Synoid",
    "Telos", "Vaykor", "Rakta",
})

# Short Chinese words that collide with non-weapon prose.
ZH_SKIP = frozenset({"翁", "毒", "光", "剑", "弓", "爪"})

# Safe shorthand aliases used in prose/tables, kept only if target exists in roster.
ZH_ALIASES = {
    "赤毒·努寇": "kuva_nukor",
    "普通努寇": "nukor",
    "信条·冷冻": "tenet_glaxion",
    "信条·循环": "tenet_cycron",
    "托里德": "torid",
    "野猪": "boar",
    "伊格尼斯": "ignis",
    "幻离子": "phantasma",
    "安培克斯": "amprex",
    "视使之触": "ocucor",
    "翠雀": "larkspur",
    "送葬者": "cortege",
    "虫置": "vermisplicer_primary",
    "凝目": "gaze_primary",
    "奏凯": "laetum",
    "兰卡": "lanka",
    "绝路": "rubico",
    "守望者": "vectis",
    "金工火神": "vulkar",
    "狙击特昂": "snipetron",
    "伯斯顿": "burston",
    "拉特昂": "latron",
    "席芭莉丝": "sybaris",
    "凤殁": "phenmor",
    "米特尔": "miter",
    "太始弓": "nataruk",
    "太史弓": "nataruk",
    "迅发电浆炮": "acceltra",
    "阿利乌双枪": "akarius",
    "异化者": "catabolyst",
    "光谱切割器": "spectra",
    "咖玛腕甲枪": "gammacor",
    "原子矿融炮": "atomos",
    "量子切割器": "quanta",
    "导热聚焦枪": "convectrix",
    "噬菌者": "phage",
    "安柏勒斯": "embolist",
    "盗贼": "furis",
    "赘骨": "onos",
    "阿索代": "athodai",
    "巴什穆": "basmu",
    "冰凇": "verglas",
    "猎豹": "panthera",
    "泰瑟步枪": "tazicor",
}

EN_SLOT_ALIASES = {
    "Gaze (Primary)": "gaze_primary",
    "Gaze (Secondary)": "gaze_secondary",
    "Vermisplicer (Primary Kitgun)": "vermisplicer_primary",
    "Vermisplicer (Primary)": "vermisplicer_primary",
    "Vermisplicer (Secondary Kitgun)": "vermisplicer_secondary",
    "Vermisplicer (Secondary)": "vermisplicer_secondary",
}

ZH_SLOT_ALIASES = {
    "凝目（主手）": "gaze_primary",
    "凝目（副手）": "gaze_secondary",
    "虫置（主手组装枪）": "vermisplicer_primary",
    "虫置（主手）": "vermisplicer_primary",
    "虫置（副手组装枪）": "vermisplicer_secondary",
    "虫置（副手）": "vermisplicer_secondary",
}

ZH_EXTRA_ALLOW = frozenset({
    "恐惧", "憎恨", "和谐", "战刃 Prime", "驱魔之刃", "翁 Prime",
})

EN_EXTRA_ALLOW = frozenset({
    "Gaze", "Pox", "Seer", "Viper",
})


def load_catalog(root: Path) -> dict:
    path = root / "docs" / "mechanics" / "catalog.yaml"
    return yaml.load(path.read_text(encoding="utf-8"), Loader=YAML_LOADER)


class WeaponLinker:
    """Longest-match-first linker mapping weapon names to /weapons/<Wiki_Name>."""

    def __init__(self, mapping: dict[str, tuple[str, str, str]], is_en: bool):
        self.mapping = mapping
        self.is_en = is_en
        names = sorted(mapping.keys(), key=lambda s: (-len(s), s))
        if not names:
            self.rx = None
        else:
            pat = "|".join(re.escape(n) for n in names)
            self.rx = re.compile(rf"(?<![A-Za-z0-9_])(?:{pat})(?![A-Za-z0-9_])")

    def link_plain_html(self, escaped_text: str, seen: dict[str, tuple[str, str]]) -> str:
        if not self.rx or not escaped_text:
            return escaped_text

        def repl(m: re.Match) -> str:
            label = m.group(0)
            href, canonical, icon = self.mapping[label]
            seen.setdefault(href, (canonical, icon))
            img = (
                f'<img class="wicon" src="{icon}" alt="" width="22" height="15" loading="lazy" decoding="async">'
                if icon
                else ""
            )
            return f'<a class="wlink" href="{href}">{img}<span>{label}</span></a>'

        return self.rx.sub(repl, escaped_text)

    def link_plain_md(self, text: str, site_url: str) -> str:
        if not self.rx or not text:
            return text

        def repl(m: re.Match) -> str:
            label = m.group(0)
            href, _, _ = self.mapping[label]
            return f"[{label}]({site_url}{href})"

        return self.rx.sub(repl, text)


def asset_icon_url(raw: str | None) -> str:
    if not raw:
        return ""
    name = raw[5:] if str(raw).startswith("wiki:") else str(raw)
    return "/img/" + quote(name + ".webp", safe="/._()-")


def resolve_zh_name(spec: dict, zh_weapons: dict) -> str | None:
    for key in (spec.get("id"), spec.get("inherits"), spec.get("transform_group")):
        if key and isinstance(zh_weapons.get(key), str):
            val = zh_weapons[key].strip()
            if val:
                return val
    return None


def resolve_icon(spec: dict, weapon_icons: dict) -> str:
    for key in (spec.get("id"), spec.get("inherits"), spec.get("transform_group")):
        if key and weapon_icons.get(key):
            return asset_icon_url(weapon_icons.get(key))
    return ""


def search_aliases_for(spec: dict) -> str:
    keys = {spec.get("id"), spec.get("inherits"), spec.get("transform_group")}
    extra = [alias for alias, wid in ZH_ALIASES.items() if wid in keys]
    return " ".join(extra)


def build_weapon_linkers(
    root: Path,
    roster_specs: list[dict],
    wiki_path_fn: Callable[[dict], str],
) -> dict[str, WeaponLinker]:
    assets_raw = yaml.load(
        (root / "data" / "assets.yaml").read_text(encoding="utf-8"),
        Loader=YAML_LOADER,
    )
    weapon_icons = assets_raw.get("weapons", {}) if isinstance(assets_raw, dict) else {}

    by_id: dict[str, tuple[str, str, str]] = {}
    spec_by_id: dict[str, dict] = {}
    en_map: dict[str, tuple[str, str, str]] = {}
    for spec in roster_specs:
        wid = spec["id"]
        name = spec["name"]
        href = wiki_path_fn(spec)
        icon = resolve_icon(spec, weapon_icons)
        by_id[wid] = (href, name, icon)
        spec_by_id[wid] = spec
        for alt_id in (spec.get("inherits"), spec.get("transform_group")):
            if alt_id:
                by_id.setdefault(alt_id, (href, name, icon))
                spec_by_id.setdefault(alt_id, spec)
        if name not in EN_SKIP or name in EN_EXTRA_ALLOW:
            en_map[name] = (href, name, icon)

    zh_raw = yaml.load(
        (root / "data" / "i18n" / "zh" / "names.yaml").read_text(encoding="utf-8"),
        Loader=YAML_LOADER,
    )
    zh_weapons = zh_raw.get("weapons", {}) if isinstance(zh_raw, dict) else {}
    zh_map: dict[str, tuple[str, str, str]] = {}
    for spec in roster_specs:
        wid = spec["id"]
        href, en_name, icon = by_id[wid]
        cn = resolve_zh_name(spec, zh_weapons)
        if cn and len(cn) >= 2 and cn not in ZH_SKIP:
            zh_map.setdefault(cn, (href, cn, icon))
        if en_name in en_map and len(en_name) >= 4:
            zh_map.setdefault(en_name, (href, cn or en_name, icon))

    for alias, wid in EN_SLOT_ALIASES.items():
        if wid in by_id:
            en_map[alias] = by_id[wid]

    for alias, wid in ZH_SLOT_ALIASES.items():
        if wid in by_id:
            href, _, icon = by_id[wid]
            zh_map[alias] = (href, alias, icon)

    for alias, wid in ZH_ALIASES.items():
        if wid in by_id:
            href, _, icon = by_id[wid]
            spec = spec_by_id.get(wid, {})
            display = resolve_zh_name(spec, zh_weapons) or zh_weapons.get(wid, alias)
            zh_map.setdefault(alias, (href, display, icon))

    return {
        "en": WeaponLinker(en_map, is_en=True),
        "zh": WeaponLinker(zh_map, is_en=False),
    }


HEADING_ID_RE = re.compile(r"^(.*?)\s*\{#([a-z0-9-]+)\}\s*$")


def split_heading_id(raw: str) -> tuple[str, str | None]:
    m = HEADING_ID_RE.match(raw.strip())
    if m:
        return m.group(1).strip(), m.group(2)
    return raw.strip(), None


def slugify_heading(text: str, used: set[str], fallback_idx: int) -> str:
    title, explicit = split_heading_id(text)
    if explicit:
        slug = explicit
    else:
        clean = re.sub(r"`|\*\*|\*", "", title).strip()
        ascii_part = re.sub(r"[^a-zA-Z0-9]+", "-", clean).strip("-").lower()
        slug = ascii_part if len(ascii_part) >= 3 else f"section-{fallback_idx}"
    base = slug
    n = 2
    while slug in used:
        slug = f"{base}-{n}"
        n += 1
    used.add(slug)
    return slug


INLINE_RE = re.compile(
    r"(\*\*`[^`]+`\*\*|\*\*[^*\n]+\*\*|`[^`]+`|\*[^*\n]+\*|\[[^\]]+\]\([^)]+\))"
)


def render_inline_html(
    text: str,
    linker: WeaponLinker | None,
    seen: dict[str, str],
    allow_links: bool = True,
) -> str:
    out: list[str] = []
    pos = 0
    for m in INLINE_RE.finditer(text):
        if m.start() > pos:
            chunk = html_mod.escape(text[pos : m.start()])
            out.append(linker.link_plain_html(chunk, seen) if (linker and allow_links) else chunk)
        tok = m.group(0)
        if tok.startswith("**`") and tok.endswith("`**"):
            out.append(f"<strong><code>{html_mod.escape(tok[3:-3])}</code></strong>")
        elif tok.startswith("**") and tok.endswith("**"):
            inner = render_inline_html(tok[2:-2], linker, seen, allow_links=allow_links)
            out.append(f"<strong>{inner}</strong>")
        elif tok.startswith("`") and tok.endswith("`"):
            out.append(f"<code>{html_mod.escape(tok[1:-1])}</code>")
        elif tok.startswith("*") and tok.endswith("*"):
            inner = render_inline_html(tok[1:-1], linker, seen, allow_links=allow_links)
            out.append(f"<em>{inner}</em>")
        elif tok.startswith("["):
            lm = re.match(r"\[([^\]]+)\]\(([^)]+)\)", tok)
            if lm:
                lbl = html_mod.escape(lm.group(1))
                href = html_mod.escape(lm.group(2), quote=True)
                ext = ' target="_blank" rel="noopener"' if href.startswith("http") else ""
                out.append(f'<a href="{href}"{ext}>{lbl}</a>')
            else:
                out.append(html_mod.escape(tok))
        pos = m.end()
    if pos < len(text):
        chunk = html_mod.escape(text[pos:])
        out.append(linker.link_plain_html(chunk, seen) if (linker and allow_links) else chunk)
    return "".join(out)


def render_mermaid_as_flow(block_lines: list[str]) -> str:
    """Turn simple Mermaid flowchart lines into semantic HTML steps (zero JS)."""
    nodes: dict[str, str] = {}
    edges: list[tuple[str, str, str]] = []
    node_re = re.compile(r'([A-Za-z0-9_]+)\["([^"]+)"\]')
    edge_re = re.compile(r'([A-Za-z0-9_]+)(?:\["[^"]+"\])?\s*-->(?:\|"([^"]+)"\|)?\s*([A-Za-z0-9_]+)')
    for raw in block_lines:
        ln = raw.strip()
        if not ln or ln.startswith("flowchart") or ln.startswith("graph"):
            continue
        for nm in node_re.finditer(ln):
            nodes[nm.group(1)] = nm.group(2).replace("<br/>", " · ").replace("<br>", " · ")
        em = edge_re.search(ln)
        if em:
            lbl = (em.group(2) or "").replace("<br/>", " · ").replace("<br>", " · ")
            edges.append((em.group(1), lbl, em.group(3)))
    if not nodes:
        code = html_mod.escape("\n".join(block_lines))
        return f'<pre class="mech-formula"><code>{code}</code></pre>'

    items = []
    for nid, label in nodes.items():
        outs = [f"{('[' + lbl + '] ' if lbl else '')}→ {nodes.get(dst, dst)}" for src, lbl, dst in edges if src == nid]
        arrow_html = (
            '<div class="mf-next">' + " &nbsp;·&nbsp; ".join(html_mod.escape(x) for x in outs) + "</div>"
            if outs
            else ""
        )
        items.append(
            f'<li class="mf-node"><div class="mf-label">{html_mod.escape(label)}</div>{arrow_html}</li>'
        )
    return '<ol class="mech-flow">' + "".join(items) + "</ol>"


def link_markdown_body(md_text: str, linker: WeaponLinker, site_url: str) -> str:
    """Auto-link weapon names inside markdown prose/tables while preserving code and links."""
    lines = md_text.splitlines()
    out: list[str] = []
    in_fence = False
    for line in lines:
        s = line.strip()
        if s.startswith("```"):
            in_fence = not in_fence
            out.append(line)
            continue
        if in_fence or s.startswith("> **Author") or s.startswith("> **整理与署名"):
            out.append(line)
            continue
        if s.startswith("#"):
            out.append(re.sub(r"\s*\{#[a-z0-9-]+\}\s*$", "", line))
            continue
        # Link only outside inline code spans and existing markdown links.
        parts = re.split(r"(`[^`]+`|\[[^\]]+\]\([^)]+\))", line)
        rebuilt = []
        for part in parts:
            if not part or part.startswith("`") or (part.startswith("[") and "](" in part):
                rebuilt.append(part)
            else:
                rebuilt.append(linker.link_plain_md(part, site_url))
        out.append("".join(rebuilt))
    return "\n".join(out).rstrip() + "\n"


def render_markdown_html(
    md_text: str,
    linker: WeaponLinker,
    widget_html: str = "",
    widget_anchor: str = "",
) -> tuple[str, list[tuple[int, str, str]], dict[str, str]]:
    """Convert article markdown into HTML, TOC entries, and referenced weapons."""
    lines = md_text.splitlines()
    out: list[str] = []
    toc: list[tuple[int, str, str]] = []
    seen_weapons: dict[str, str] = {}
    used_ids: set[str] = set()
    widget_inserted = False
    i, n = 0, len(lines)
    sec_counter = 0

    def render_cell(txt: str, allow_links: bool = True) -> str:
        subs = [s.strip() for s in re.split(r"<br\s*/?>", txt)]
        return "<br>".join(render_inline_html(s, linker, seen_weapons, allow_links=allow_links) for s in subs)

    while i < n:
        line = lines[i]
        s = line.strip()
        if not s:
            i += 1
            continue
        if s == "---":
            out.append("<hr>")
            i += 1
            continue
        if s.startswith("```"):
            lang = s[3:].strip().lower()
            block: list[str] = []
            i += 1
            while i < n and not lines[i].strip().startswith("```"):
                block.append(lines[i])
                i += 1
            i += 1
            if lang == "mermaid":
                out.append(render_mermaid_as_flow(block))
            else:
                out.append(f'<pre class="mech-formula"><code>{html_mod.escape(chr(10).join(block))}</code></pre>')
            continue
        if s.startswith("|") and i + 1 < n and lines[i + 1].strip().startswith("|"):
            tbl_lines: list[str] = []
            while i < n and lines[i].strip().startswith("|"):
                tbl_lines.append(lines[i])
                i += 1
            rows, aligns = [], []
            for idx, ln in enumerate(tbl_lines):
                cells = [c.strip() for c in ln.strip().strip("|").split("|")]
                if idx == 1 and all(re.match(r"^:?-{2,}:?$", c) for c in cells):
                    for c in cells:
                        if c.startswith(":") and c.endswith(":"):
                            aligns.append("center")
                        elif c.endswith(":"):
                            aligns.append("right")
                        else:
                            aligns.append("left")
                    continue
                rows.append(cells)
            if rows:
                thead = "<tr>" + "".join(
                    f'<th style="text-align:{aligns[ci] if ci < len(aligns) else "left"}">'
                    f"{render_cell(c, allow_links=False)}</th>"
                    for ci, c in enumerate(rows[0])
                ) + "</tr>"
                body_rows = []
                for r in rows[1:]:
                    tds = "".join(
                        f'<td style="text-align:{aligns[ci] if ci < len(aligns) else "left"}">'
                        f"{render_cell(c, allow_links=True)}</td>"
                        for ci, c in enumerate(r)
                    )
                    body_rows.append(f"<tr>{tds}</tr>")
                out.append(
                    f'<div class="mech-table-wrap"><table class="mech-table"><thead>{thead}</thead>'
                    f'<tbody>{"".join(body_rows)}</tbody></table></div>'
                )
            continue
        if s.startswith(">"):
            bq: list[str] = []
            while i < n and lines[i].strip().startswith(">"):
                bq.append(re.sub(r"^>\s?", "", lines[i].strip()))
                i += 1
            # Skip redundant attribution header already shown in page chrome.
            joined = "\n".join(bq)
            if joined.startswith("**整理与署名**") or joined.startswith("**Author & Attribution**"):
                continue
            inner_html = "<br>".join(
                render_inline_html(ln, linker, seen_weapons, allow_links=True) for ln in bq if ln
            )
            out.append(f'<blockquote class="mech-note">{inner_html}</blockquote>')
            continue
        hm = re.match(r"^(#{1,4})\s+(.*)$", s)
        if hm:
            lvl = len(hm.group(1))
            raw_title = hm.group(2).strip()
            if lvl == 1:
                i += 1
                continue
            sec_counter += 1
            hid = slugify_heading(raw_title, used_ids, sec_counter)
            display_title, _ = split_heading_id(raw_title)
            clean_txt = re.sub(r"`|\*\*|\*", "", display_title).strip()
            if lvl in (2, 3):
                toc.append((lvl, hid, clean_txt))
            title_html = render_inline_html(display_title, None, seen_weapons, allow_links=False)
            out.append(
                f'<h{lvl} id="{hid}">{title_html}'
                f'<a class="mech-anchor" href="#{hid}" aria-label="Link to section">#</a></h{lvl}>'
            )
            if widget_html and not widget_inserted and lvl == 2 and (
                (widget_anchor and hid == widget_anchor)
                or (not widget_anchor and ("Magnetic" in clean_txt or "磁力" in clean_txt) and sec_counter >= 4)
            ):
                out.append(widget_html)
                widget_inserted = True
            i += 1
            continue
        bm = re.match(r"^(\s*)([*\-])\s+(.*)$", line)
        if bm:
            items_html: list[str] = []
            while i < n:
                m_item = re.match(r"^(\s*)([*\-])\s+(.*)$", lines[i])
                if not m_item:
                    break
                indent = len(m_item.group(1))
                text_parts = [m_item.group(3).strip()]
                i += 1
                while (
                    i < n
                    and lines[i].startswith("  ")
                    and not re.match(r"^\s*([*\-]|\d+\.)\s+", lines[i])
                    and not lines[i].strip().startswith("```")
                    and lines[i].strip()
                ):
                    text_parts.append(lines[i].strip())
                    i += 1
                cls = ' class="sub"' if indent >= 2 else ""
                body = "<br>".join(render_inline_html(tp, linker, seen_weapons) for tp in text_parts)
                items_html.append(f"<li{cls}>{body}</li>")
            out.append('<ul class="mech-list">' + "".join(items_html) + "</ul>")
            continue
        om = re.match(r"^(\s*)(\d+)\.\s+(.*)$", line)
        if om:
            items_html = []
            while i < n:
                m_item = re.match(r"^(\s*)(\d+)\.\s+(.*)$", lines[i])
                if not m_item:
                    break
                text_parts = [m_item.group(3).strip()]
                i += 1
                while (
                    i < n
                    and lines[i].startswith("  ")
                    and not re.match(r"^\s*([*\-]|\d+\.)\s+", lines[i])
                    and not lines[i].strip().startswith("```")
                    and lines[i].strip()
                ):
                    text_parts.append(lines[i].strip())
                    i += 1
                body = "<br>".join(render_inline_html(tp, linker, seen_weapons) for tp in text_parts)
                items_html.append(f"<li>{body}</li>")
            out.append('<ol class="mech-list">' + "".join(items_html) + "</ol>")
            continue
        # Footer italics line already covered by site footer.
        if (s.startswith("*本文由") or s.startswith("*Published by")) and s.endswith("*"):
            i += 1
            continue
        out.append(f"<p>{render_inline_html(s, linker, seen_weapons)}</p>")
        i += 1

    return "\n".join(out), toc, seen_weapons


def magnetic_widget_html(lang: str) -> str:
    zh = lang == "zh"
    lbl_title = "磁力破防电实时试算" if zh else "Magnetic Break Calculator"
    lbl_pool = "最大护盾 / 超宏防护" if zh else "Max Shield / Overguard"
    lbl_w = "击破武器档位（原生弱点 W）" if zh else "Breaking Weapon Tier (Innate W)"
    lbl_n = "破防时磁力层数 (1–10)" if zh else "Magnetic Stacks (1–10)"
    lbl_elec = "击破武器 +电击元素%" if zh else "Breaking Weapon +Electricity %"
    lbl_sd = "+异常伤害%（S² 双吃）" if zh else "+Status Damage % (S²)"
    lbl_proxy = "目标弱点系数 (V, A)" if zh else "Target Weakpoint Factor (V, A)"
    lbl_norm = "基础源值 → 归一化" if zh else "Source → Normalized"
    lbl_s1 = "第一段破防直伤包" if zh else "Stage 1 Break Packet"
    lbl_s2 = "第二段电击每跳" if zh else "Stage 2 Electric Tick"
    opts_w = (
        '<option value="0.0">W = 0.0 (赤毒·努寇 / 全部近战)</option>'
        '<option value="0.2">W = 0.2 (托里德 / 信条·循环)</option>'
        '<option value="0.4">W = 0.4 (守望者 Prime)</option>'
        '<option value="0.5" selected>W = 0.5 (奏凯 / 伯斯顿 Prime)</option>'
        '<option value="1.0">W = 1.0 (兰卡 / 绝路 Prime)</option>'
        if zh
        else '<option value="0.0">W = 0.0 (Kuva Nukor / All Melee)</option>'
        '<option value="0.2">W = 0.2 (Torid / Tenet Cycron)</option>'
        '<option value="0.4">W = 0.4 (Vectis Prime)</option>'
        '<option value="0.5" selected>W = 0.5 (Laetum / Burston Prime)</option>'
        '<option value="1.0">W = 1.0 (Lanka / Rubico Prime)</option>'
    )
    opts_p = (
        '<option value="1,2" selected>常规人形 (V=1.0, A=2.0)</option>'
        '<option value="0.05,2">爆破型吞噬者 (V=0.05, A=2.0)</option>'
        '<option value="0,1">科腐巴鲍 / 追随者 (系数 1.0)</option>'
        if zh
        else '<option value="1,2" selected>Standard Humanoid (V=1.0, A=2.0)</option>'
        '<option value="0.05,2">Demolisher Devourer (V=0.05, A=2.0)</option>'
        '<option value="0,1">Techrot Babau / Acolytes (1.0x)</option>'
    )
    return f"""<div class="mech-calc" id="magnetic-calculator">
<h3>{lbl_title}</h3>
<div class="mc-grid">
  <label>{lbl_pool}<input id="mc-pool" type="number" value="103623" min="1" step="1000"></label>
  <label>{lbl_w}<select id="mc-w">{opts_w}</select></label>
  <label>{lbl_n}<input id="mc-n" type="number" value="10" min="1" max="10"></label>
  <label>{lbl_elec}<input id="mc-elec" type="number" value="165" min="0" step="15"></label>
  <label>{lbl_sd}<input id="mc-sd" type="number" value="0" min="0" step="10"></label>
  <label>{lbl_proxy}<select id="mc-proxy">{opts_p}</select></label>
</div>
<div class="mc-out">
  <div><span>{lbl_norm}</span><strong id="mc-norm">3,454</strong><small id="mc-q">Q = 5,181</small></div>
  <div><span>{lbl_s1}</span><strong id="mc-s1">6,908</strong><small>{"身体 · 剥甲" if zh else "Body · unarmored"}</small></div>
  <div><span>{lbl_s2}</span><strong id="mc-s2">9,153</strong><small id="mc-tot">6 ticks: 54,918</small></div>
</div>
</div>
<script>(function(){{
  function g(id){{return document.getElementById(id);}}
  function run(){{
    var pool=Math.max(0,Number(g("mc-pool").value)||0);
    var W=Number(g("mc-w").value)||0;
    var N=Math.min(10,Math.max(1,Number(g("mc-n").value)||1));
    var elec=(Number(g("mc-elec").value)||0)/100;
    var S=1+(Number(g("mc-sd").value)||0)/100;
    var p=g("mc-proxy").value.split(",").map(Number), V=p[0], A=p[1];
    var Q=pool*0.005*N;
    var norm=V===0&&A===1?Q:Q/(1+Math.max(W,0)*V);
    var pb=norm*S*A;
    var seed=pb*S;
    var tick=Math.max(1,0.5*seed)*(1+elec);
    var s1=Math.round(pb), s2=Math.round(tick);
    g("mc-norm").textContent=Math.round(norm).toLocaleString();
    g("mc-q").textContent="Q = "+Math.round(Q).toLocaleString();
    g("mc-s1").textContent=s1.toLocaleString();
    g("mc-s2").textContent=s2.toLocaleString();
    g("mc-tot").textContent="6 ticks: "+(s2*6).toLocaleString();
  }}
  ["mc-pool","mc-w","mc-n","mc-elec","mc-sd","mc-proxy"].forEach(function(id){{
    var el=g(id); if(el){{el.addEventListener("input",run); el.addEventListener("change",run);}}
  }});
  run();
}})();</script>"""


def extra_hit_widget_html(lang: str) -> str:
    zh = lang == "zh"
    lbl_title = "额外打击段与隐藏物理面板实时试算" if zh else "Extra Hit & Hidden IPS Calculator"
    lbl_weapon = "预设武器（卡面 → 隐藏 冲/穿/切）" if zh else "Weapon Preset (Card → Hidden I/P/S)"
    lbl_member = "额外打击段成员" if zh else "Extra Hit Source"
    lbl_str = "战甲技能强度 %" if zh else "Ability Strength %"
    lbl_elem = "总元素卡加成 %" if zh else "Total Elemental Mod %"
    lbl_phys = "物理 Mod / 紫卡物理词条" if zh else "Physical Mod / Riven IPS"
    lbl_fac = "派系歧视加成 % (F)" if zh else "Faction Bonus % (F)"
    lbl_part = "命中部位倍率" if zh else "Body Part Multiplier"
    lbl_o1 = "武器直伤（F¹）" if zh else "Weapon Hit (F¹)"
    lbl_o2 = "额外段直伤（F²）" if zh else "Extra Hit (F²)"
    lbl_o3 = "额外段 DoT 单跳（F³）" if zh else "Extra Hit DoT Tick (F³)"
    # preset value: cardI,cardP,cardS|hidI,hidP,hidS
    opts_w = (
        '<option value="1,0,0|0.1,0.8,0.1" selected>阿利乌双枪 Prime（100/0/0 → 10/80/10）</option>'
        '<option value="0.1,0.6,0.3|0.1,0.8,0.1">奏凯 普通（10/60/30 → 10/80/10）</option>'
        '<option value="0.28,0.42,0.3|0,0,0">逐枭 灵化（28/42/30 → 0/0/0）</option>'
        '<option value="0.25,0.5,0.25|1,0,0">凤殁 灵化（25/50/25 → 100/0/0）</option>'
        '<option value="0.1,0.42,0.48|0,0,1">猛毒（10/42/48 → 0/0/100）</option>'
        '<option value="1,0,0|0.3333,0.3333,0.3333">迅发电浆炮 Prime（100/0/0 → 均分）</option>'
        '<option value="0.3333,0.3333,0.3333|0.3333,0.3333,0.3333">即中 / 射线武器（无错位）</option>'
        if zh
        else '<option value="1,0,0|0.1,0.8,0.1" selected>Akarius Prime (100/0/0 → 10/80/10)</option>'
        '<option value="0.1,0.6,0.3|0.1,0.8,0.1">Laetum Base (10/60/30 → 10/80/10)</option>'
        '<option value="0.28,0.42,0.3|0,0,0">Felarx Incarnon (28/42/30 → 0/0/0)</option>'
        '<option value="0.25,0.5,0.25|1,0,0">Phenmor Incarnon (25/50/25 → 100/0/0)</option>'
        '<option value="0.1,0.42,0.48|0,0,1">Komorex (10/42/48 → 0/0/100)</option>'
        '<option value="1,0,0|0.3333,0.3333,0.3333">Acceltra Prime (100/0/0 → Equal Thirds)</option>'
        '<option value="0.3333,0.3333,0.3333|0.3333,0.3333,0.3333">Hitscan / Beam (No Mismatch)</option>'
    )
    # member value: baseShare,reweigh(1/0),doublePart(1/0),dotMode(0=none,1=elem,2=gas),scalesStr(1/0)
    opts_m = (
        '<option value="0.30,1,0,1,1" selected>剧毒鞭笞 Saryn 3（30% · 隐藏面板 · 必毒）</option>'
        '<option value="0.60,1,0,1,1">剧毒鞭笞 近战（60% · 隐藏面板 · 必毒）</option>'
        '<option value="0.26,0,1,0,1">真理密语 Xaku 1（26% · 投射物面板 · 双吃弱点）</option>'
        '<option value="0.40,0,0,1,1">蛛丝步法 Oraxia 常态（40% · 直接拷贝 · 最高优先）</option>'
        '<option value="0.80,0,0,1,1">蛛丝步法 Oraxia 壁面攀附（80% · 直接拷贝 · 最高优先）</option>'
        '<option value="0.25,0,0,1,1">补给 Cyte-09 常规（25% · 直接拷贝 · 中优先）</option>'
        '<option value="0.50,0,0,1,1">补给 Cyte-09 狙击（50% · 直接拷贝 · 中优先）</option>'
        '<option value="0.30,0,0,1,1">烙魔符文 Uriel（30% 必火 + 30% 射速 · 中优先）</option>'
        '<option value="0.50,0,0,0,0">霜花 Narin（固定 50% 必冰 · 不吃强度 · 中优先）</option>'
        '<option value="0.75,0,0,2,0">胃无力 Grendel 满腹（固定 75% 必毒气 · 中优先）</option>'
        '<option value="0.25,0,0,1,0">侦察者 完美装填（固定 25% 必火 · 最低优先）</option>'
        if zh
        else '<option value="0.30,1,0,1,1" selected>Toxic Lash — Guns (30% · hidden IPS · Toxin)</option>'
        '<option value="0.60,1,0,1,1">Toxic Lash — Melee (60% · hidden IPS · Toxin)</option>'
        '<option value="0.26,0,1,0,1">Xata&#39;s Whisper (26% · projectile panel · 2x weakpoint)</option>'
        '<option value="0.40,0,0,1,1">Silken Stride — Standing (40% · copies hit · Max prio)</option>'
        '<option value="0.80,0,0,1,1">Silken Stride — Wall-Latch (80% · copies hit · Max prio)</option>'
        '<option value="0.25,0,0,1,1">Resupply — Standard (25% · copies hit · Medium prio)</option>'
        '<option value="0.50,0,0,1,1">Resupply — Sniper (50% · copies hit · Medium prio)</option>'
        '<option value="0.30,0,0,1,1">Demonium Rune — Uriel (30% Heat + 30% FR · Medium prio)</option>'
        '<option value="0.50,0,0,0,0">Sangodae — Narin (50% fixed Cold · Medium prio)</option>'
        '<option value="0.75,0,0,2,0">Gastroparesis — Grendel 5x (75% fixed Gas · Medium prio)</option>'
        '<option value="0.25,0,0,1,0">Reconifex Active Reload (25% fixed Heat · Low prio)</option>'
    )
    opts_p = (
        '<option value="0,0,0">无物理卡（基准）</option>'
        '<option value="1.2,0,0">+120% 冲击</option>'
        '<option value="0,1.2,0" selected>+120% 穿刺</option>'
        '<option value="0,0,1.2">+120% 切割</option>'
        '<option value="-1.0,0,0">-100% 冲击紫卡负词条</option>'
        if zh
        else '<option value="0,0,0">No physical mod (Baseline)</option>'
        '<option value="1.2,0,0">+120% Impact</option>'
        '<option value="0,1.2,0" selected>+120% Puncture</option>'
        '<option value="0,0,1.2">+120% Slash</option>'
        '<option value="-1.0,0,0">-100% Impact Riven Curse</option>'
    )
    opts_pt = (
        '<option value="1" selected>1× 躯干</option>'
        '<option value="3">3× 爆头弱点</option>'
        if zh
        else '<option value="1" selected>1x Body</option>'
        '<option value="3">3x Headshot</option>'
    )
    no_dot_txt = "虚空 / 冰冻（无持续跳伤）" if zh else "Void / Cold (no DoT)"
    return f"""<div class="mech-calc" id="extra-hit-calculator">
<h3>{lbl_title}</h3>
<div class="mc-grid">
  <label>{lbl_weapon}<select id="eh-w">{opts_w}</select></label>
  <label>{lbl_member}<select id="eh-m">{opts_m}</select></label>
  <label>{lbl_phys}<select id="eh-phys">{opts_p}</select></label>
  <label>{lbl_str}<input id="eh-str" type="number" value="100" min="10" step="25"></label>
  <label>{lbl_elem}<input id="eh-elem" type="number" value="180" min="0" step="30"></label>
  <label>{lbl_fac}<input id="eh-fac" type="number" value="55" min="0" step="5"></label>
  <label>{lbl_part}<select id="eh-part">{opts_pt}</select></label>
</div>
<div class="mc-out">
  <div><span>{lbl_o1}</span><strong id="eh-o1">434</strong><small id="eh-s1"></small></div>
  <div><span>{lbl_o2}</span><strong id="eh-o2">271</strong><small id="eh-s2"></small></div>
  <div><span>{lbl_o3}</span><strong id="eh-o3">399</strong><small id="eh-s3"></small></div>
</div>
</div>
<script>(function(){{
  function g(id){{return document.getElementById(id);}}
  var noDot={json.dumps(no_dot_txt, ensure_ascii=False)};
  var isZh={"true" if zh else "false"};
  function run(){{
    var wp=g("eh-w").value.split("|");
    var card=wp[0].split(",").map(Number), hid=wp[1].split(",").map(Number);
    var mp=g("eh-m").value.split(",").map(Number);
    var scalesStr=mp.length<5||mp[4]===1;
    var strMult=scalesStr?(Math.max(10,Number(g("eh-str").value)||100)/100):1;
    var share=mp[0]*strMult;
    var reweigh=mp[1]===1, dblPart=mp[2]===1, dotMode=mp[3];
    var elem=Math.max(0,Number(g("eh-elem").value)||0)/100;
    var phys=g("eh-phys").value.split(",").map(Number);
    var F=1+Math.max(0,Number(g("eh-fac").value)||0)/100;
    var part=Number(g("eh-part").value)||1;
    var base=100;
    var cBr=Math.max(0.01,1+elem+card[0]*phys[0]+card[1]*phys[1]+card[2]*phys[2]);
    var hBr=Math.max(0.01,1+elem+hid[0]*phys[0]+hid[1]*phys[1]+hid[2]*phys[2]);
    var bBr=1+elem;
    var hit=base*cBr*part*F;
    var effBr=reweigh?hBr:cBr;
    var xh=base*effBr*part*(dblPart?part:1)*share*F*F;
    var xhBase=base*bBr*part*(dblPart?part:1)*share*F*F;
    var delta=(xh/xhBase-1)*100;
    var matchMod=dotMode===2?0:(elem>=0.9?0.9:elem);
    g("eh-o1").textContent=hit.toFixed(1);
    g("eh-s1").textContent=(isZh?"卡面括号 ":"Card bracket ")+cBr.toFixed(2)+"×";
    g("eh-o2").textContent=xh.toFixed(1);
    g("eh-s2").textContent=(isZh?"实际括号 ":"Eff. bracket ")+effBr.toFixed(2)+"× ("+(delta>=0?"+":"")+delta.toFixed(1)+"%)";
    if(dotMode>0){{
      var tick=0.5*xh*(1+matchMod)*F;
      g("eh-o3").textContent=tick.toFixed(1);
      g("eh-s3").textContent=(isZh?"6 跳累计 ":"6 ticks: ")+(tick*6).toFixed(0);
    }}else{{
      g("eh-o3").textContent="—";
      g("eh-s3").textContent=noDot;
    }}
  }}
  ["eh-w","eh-m","eh-phys","eh-str","eh-elem","eh-fac","eh-part"].forEach(function(id){{
    var el=g(id); if(el){{el.addEventListener("input",run); el.addEventListener("change",run);}}
  }});
  run();
}})();</script>"""


MECH_CSS = """
.mech-wrap{max-width:1060px;margin:0 auto;padding:20px 18px 64px}
.mech-head{margin:0 0 18px;padding-bottom:14px;border-bottom:1px solid var(--line)}
.mech-head h1{margin:0 0 8px;font-size:24px;line-height:1.25}
.mech-head p{margin:0;color:var(--text-2);max-width:780px}
.mech-cards{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:14px}
@media(max-width:760px){.mech-cards{grid-template-columns:1fr}}
.mech-card{display:flex;flex-direction:column;gap:8px;padding:18px 20px;background:var(--surface);border:1px solid var(--line);border-radius:10px;text-decoration:none;color:var(--text)}
.mech-card:hover{border-color:var(--accent)}
.mech-card h2{margin:0;font-size:17px;line-height:1.35;color:var(--text)}
.mech-card p{margin:0;font-size:13.5px;color:var(--text-2);line-height:1.55}
.mech-card-meta{margin-top:auto;padding-top:8px;border-top:1px solid var(--line);display:flex;justify-content:space-between;font-size:12px;color:var(--muted)}
.mech-layout{display:grid;grid-template-columns:minmax(0,1fr) 248px;gap:22px;align-items:start}
.mech-article{background:var(--surface);border:1px solid var(--line);border-radius:10px;padding:24px 28px;min-width:0}
@media(max-width:600px){.mech-article{padding:16px}}
.mech-crumb{font-size:12.5px;color:var(--muted);margin-bottom:8px;display:flex;gap:6px;flex-wrap:wrap;align-items:center}
.mech-crumb a{color:var(--text-2);text-decoration:none}
.mech-crumb a:hover{color:var(--accent)}
.mech-article h1{margin:0 0 8px;font-size:24px;line-height:1.28}
.mech-meta{display:flex;gap:14px;flex-wrap:wrap;font-size:12.5px;color:var(--muted);padding-bottom:14px;margin-bottom:18px;border-bottom:1px solid var(--line)}
.mech-meta a{color:var(--accent);text-decoration:none}
.mech-article h2{margin:26px 0 10px;padding-bottom:6px;border-bottom:1px solid var(--line);font-size:18px;line-height:1.35}
.mech-article h3{margin:18px 0 8px;font-size:15.5px;color:var(--text)}
.mech-article h4{margin:14px 0 6px;font-size:14px;color:var(--text-2)}
.mech-anchor{margin-left:6px;font-size:12px;color:var(--muted);text-decoration:none;opacity:.55}
.mech-anchor:hover{opacity:1;color:var(--accent)}
.mech-article p{margin:0 0 10px;line-height:1.68}
.mech-article hr{border:0;border-top:1px solid var(--line);margin:20px 0}
.mech-article code{font-family:ui-monospace,SFMono-Regular,Menlo,Consolas,monospace;font-size:.9em;background:var(--panel2);padding:1px 5px;border-radius:4px}
.mech-formula{margin:12px 0;padding:11px 14px;background:var(--panel3);border:1px solid var(--line);border-left:3px solid var(--accent);border-radius:6px;overflow-x:auto;font-family:ui-monospace,SFMono-Regular,Menlo,Consolas,monospace;font-size:12.5px;line-height:1.6}
.mech-formula code{background:none;padding:0}
.mech-note{margin:12px 0;padding:10px 14px;background:var(--panel3);border:1px solid var(--line);border-left:3px solid var(--gold);border-radius:6px;color:var(--text-2);font-size:13.5px;line-height:1.6}
.mech-list{margin:6px 0 12px;padding-left:20px;line-height:1.65}
.mech-list li{margin-bottom:4px}
.mech-list li.sub{margin-left:18px;list-style-type:circle}
.mech-table-wrap{overflow-x:auto;margin:12px 0}
.mech-table{width:100%;border-collapse:collapse;font-size:13px;line-height:1.5}
.mech-table th{background:var(--panel2);border-bottom:1px solid var(--line);padding:7px 9px;font-size:12px;color:var(--text-2);white-space:nowrap}
.mech-table td{border-bottom:1px solid var(--line);padding:7px 9px;vertical-align:top}
.mech-table tr:hover td{background:var(--panel3)}
.wlink{display:inline-flex;align-items:center;gap:4px;color:var(--accent);text-decoration:none;vertical-align:baseline}
.wlink span{border-bottom:1px dotted color-mix(in srgb,var(--accent) 45%,transparent)}
.wlink:hover span{border-bottom-style:solid}
.wicon{width:22px;height:15px;object-fit:contain;flex:none;vertical-align:-2px;filter:drop-shadow(0 0 1px rgba(0,0,0,.35))}
.mech-wlist a{display:inline-flex;align-items:center;gap:4px;font-size:12px;padding:3px 7px;border-radius:5px;background:var(--panel2);border:1px solid var(--line);color:var(--text);text-decoration:none}
.mech-wlist a:hover{border-color:var(--accent);color:var(--accent)}
.mech-flow{list-style:none;margin:12px 0;padding:12px 14px;background:var(--panel3);border:1px solid var(--line);border-radius:8px;display:grid;gap:8px}
.mf-node{padding:7px 10px;background:var(--surface);border:1px solid var(--line);border-radius:6px}
.mf-label{font-weight:600;font-size:13px;color:var(--text)}
.mf-next{font-size:12px;color:var(--text-2);margin-top:3px}
.mech-aside{position:sticky;top:64px;display:flex;flex-direction:column;gap:12px}
@media(max-width:880px){.mech-layout{grid-template-columns:1fr}.mech-aside{position:static;top:auto;order:0}}
.mech-box{background:var(--surface);border:1px solid var(--line);border-radius:10px;padding:13px 14px}
.mech-box h3{margin:0 0 8px;font-size:11.5px;text-transform:uppercase;letter-spacing:.05em;color:var(--muted)}
.mech-toc{list-style:none;margin:0;padding:0;display:flex;flex-direction:column;gap:4px;font-size:12.5px}
.mech-toc li.l3{padding-left:10px;font-size:12px}
.mech-toc a{color:var(--text-2);text-decoration:none}
.mech-toc a:hover{color:var(--accent)}
.mech-wlist{display:flex;flex-wrap:wrap;gap:5px}
.mech-btn{display:inline-flex;align-items:center;gap:4px;padding:3px 8px;border-radius:6px;font:inherit;font-size:12px;background:var(--panel2);border:1px solid var(--line);color:var(--text);cursor:pointer}
.mech-btn:hover{border-color:var(--accent);color:var(--accent)}
.mech-aside-links{display:flex;flex-wrap:wrap;gap:10px;font-size:12px;color:var(--muted);padding:0 4px}
.mech-aside-links a,.mech-aside-links button{background:none;border:0;padding:0;font:inherit;color:var(--muted);text-decoration:none;cursor:pointer}
.mech-aside-links a:hover,.mech-aside-links button:hover{color:var(--accent)}
.mech-calc{margin:16px 0;padding:14px 16px;background:var(--panel3);border:1px solid var(--line);border-radius:8px}
.mech-calc h3{margin:0 0 10px;font-size:14px}
.mc-grid{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:8px;margin-bottom:10px}
@media(max-width:640px){.mc-grid{grid-template-columns:1fr}}
.mc-grid label{display:flex;flex-direction:column;gap:3px;font-size:11.5px;color:var(--muted)}
.mc-grid input,.mc-grid select{padding:5px 8px;font:inherit;font-size:13px;background:var(--surface);border:1px solid var(--line);border-radius:6px;color:var(--text)}
.mc-out{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:8px;padding:10px;background:var(--surface);border:1px solid var(--line);border-radius:6px}
@media(max-width:640px){.mc-out{grid-template-columns:1fr}}
.mc-out span{display:block;font-size:11.5px;color:var(--muted)}
.mc-out strong{display:block;font-size:18px;font-variant-numeric:tabular-nums;color:var(--accent)}
.mc-out small{display:block;font-size:11.5px;color:var(--text-2)}
.mech-catalog{margin:22px 0 6px;border:1px solid var(--line);border-radius:8px;background:var(--panel3);padding:10px 14px}
.mech-catalog>summary{cursor:pointer;font-weight:600;font-size:14px;color:var(--text);list-style:none;display:flex;align-items:center;justify-content:space-between;gap:8px}
.mech-catalog>summary::-webkit-details-marker{display:none}
.mech-catalog>summary::after{content:"▸";color:var(--muted);font-size:13px;transition:transform .12s}
.mech-catalog[open]>summary::after{transform:rotate(90deg)}
.mech-cat-body{margin-top:12px}
.mech-filter{width:100%;max-width:360px;padding:6px 10px;margin:0 0 12px;font:inherit;font-size:13px;background:var(--surface);border:1px solid var(--line);border-radius:6px;color:var(--text)}
.mech-filter:focus{outline:none;border-color:var(--accent)}
.mech-tier{margin:10px 0 14px}
.mech-tier h4{margin:0 0 7px;font-size:13px;color:var(--text)}
.mech-tier-grid{display:flex;flex-wrap:wrap;gap:6px}
.mech-chip{display:inline-flex;align-items:center;gap:4px;padding:3px 8px;border-radius:6px;font-size:12.5px;background:var(--surface);border:1px solid var(--line);color:var(--text);text-decoration:none}
.mech-chip:hover{border-color:var(--accent);color:var(--accent)}
.mech-subcat{margin-top:10px;padding:8px 10px;border:1px solid var(--line);border-radius:6px;background:var(--surface)}
.mech-subcat>summary{cursor:pointer;font-size:12.5px;color:var(--text-2);font-weight:600}
.mech-toc-fold>summary{cursor:pointer;font-size:11.5px;font-weight:700;text-transform:uppercase;letter-spacing:.05em;color:var(--muted);list-style:none;display:flex;align-items:center;justify-content:space-between}
.mech-toc-fold>summary::-webkit-details-marker{display:none}
.mech-toc-fold>summary::after{content:"▸";font-size:12px;transition:transform .12s}
.mech-toc-fold[open]>summary::after{transform:rotate(90deg)}
.mech-toc-fold[open]>summary{margin-bottom:8px}
.mech-lang-sel{height:28px;padding:0 8px;font:inherit;font-size:12px;background:var(--plane);color:var(--text);border:1px solid var(--line);border-radius:8px;cursor:pointer}
.mech-lang-sel:hover,.mech-lang-sel:focus{outline:none;border-color:var(--accent)}
@media(max-width:900px){.mech-page .topbar-inner .menu-toggle{margin-left:auto}}
"""


def page_shell(
    *,
    lang: str,
    title: str,
    description: str,
    canonical_url: str,
    en_url: str,
    zh_url: str,
    md_path: str,
    style_href: str,
    og_image: str,
    has_og_card: bool,
    ld_blocks: list[dict],
    body_html: str,
) -> str:
    e = html_mod.escape
    zh = lang == "zh"
    html_lang = "zh-Hans" if zh else "en"
    en_path = "/mechanics" + en_url.split("/mechanics", 1)[1]
    zh_path = "/mechanics" + zh_url.split("/mechanics", 1)[1]
    other_href = en_path if zh else zh_path
    other_lbl = "English" if zh else "中文"
    other_lang = "en" if zh else "zh-Hans"
    other_code = "en" if zh else "zh"
    nav_arsenal = "军械库" if zh else "Arsenal"
    nav_bench = "基准榜" if zh else "Benchmark"
    nav_mech = "机制" if zh else "Mechanics"
    nav_utility = "工具" if zh else "Utility"
    nav_comm = "社区" if zh else "Community"
    nav_method = "方法" if zh else "Method"
    lbl_menu = "菜单" if zh else "Menu"
    lbl_settings = "设置" if zh else "Settings"
    lbl_language = "语言" if zh else "Language"
    lbl_theme_row = "主题" if zh else "Theme"
    lbl_support = "支持" if zh else "Support"
    lbl_support_title = "支持 WF模拟" if zh else "Support WFSim"
    lbl_theme = "切换浅色/深色主题" if zh else "Toggle light / dark"
    lbl_compute = "为 WF模拟 贡献算力" if zh else "Help compute WFSim"
    lbl_contrib = "贡献者" if zh else "Contributors"
    lbl_projects = "社区项目" if zh else "Community Projects"
    lbl_qq = "QQ 群" if zh else "QQ group"
    lbl_clan = "氏族" if zh else "Clan"
    mech_home = "/mechanics/zh" if zh else "/mechanics"
    method_home = "/method/zh" if zh else "/method"
    ld_html = "".join(
        f'<script type="application/ld+json">{json.dumps(b, ensure_ascii=False)}</script>\n'
        for b in ld_blocks
    )
    og_dims = '<meta property="og:image:width" content="1200">\n<meta property="og:image:height" content="630">\n' if has_og_card else ""
    tw_card = "summary_large_image" if has_og_card else "summary"
    # Match main app's wfsim-lang preference: redirect default EN route to /zh when user chose zh or browser is zh-*.
    lang_boot_js = (
        f'(function(){{try{{var s=localStorage.getItem("wfsim-lang");'
        f'if(s==="en")return;'
        f'if(s==="zh"){{location.replace({json.dumps(zh_path)}+location.hash);return;}}'
        f'var ws=navigator.languages&&navigator.languages.length?navigator.languages:[navigator.language||"en"];'
        f'for(var i=0;i<ws.length;i++){{var tag=String(ws[i]).toLowerCase();'
        f'if(tag==="zh"||tag.indexOf("zh-")===0){{location.replace({json.dumps(zh_path)}+location.hash);return;}}'
        f'if(tag==="en"||tag.indexOf("en-")===0)return;}}}}catch(e){{}}}})();'
        if not zh
        else ""
    )
    chrome_js = f"""<script>(function(){{
  var tb=document.getElementById("topbar"), mt=document.getElementById("menu-toggle");
  var cm=document.getElementById("community-menu"), ct=document.getElementById("community-toggle");
  var tm=document.getElementById("tbmore"), tt=document.getElementById("tbmore-toggle");
  var ls=document.getElementById("lang-select"), th=document.getElementById("theme-toggle");
  var routes={{en:{json.dumps(en_path)},zh:{json.dumps(zh_path)}}};
  function setMenu(on){{if(!tb||!mt)return;tb.classList.toggle("menu-open",on);mt.setAttribute("aria-expanded",String(on));}}
  function setComm(on){{if(!cm||!ct)return;cm.classList.toggle("open",on);ct.setAttribute("aria-expanded",String(on));}}
  function setMore(on){{if(!tm||!tt)return;tm.classList.toggle("open",on);tt.setAttribute("aria-expanded",String(on));}}
  if(mt)mt.addEventListener("click",function(ev){{ev.stopPropagation();setComm(false);setMore(false);setMenu(!tb.classList.contains("menu-open"));}});
  if(ct)ct.addEventListener("click",function(ev){{ev.stopPropagation();setMore(false);setComm(!cm.classList.contains("open"));}});
  if(tt)tt.addEventListener("click",function(ev){{ev.stopPropagation();setComm(false);setMore(!tm.classList.contains("open"));}});
  document.addEventListener("click",function(ev){{
    if(tb&&tb.classList.contains("menu-open")&&!tb.contains(ev.target))setMenu(false);
    if(cm&&cm.classList.contains("open")&&!cm.contains(ev.target))setComm(false);
    if(tm&&tm.classList.contains("open")&&!tm.contains(ev.target))setMore(false);
  }});
  document.addEventListener("keydown",function(ev){{if(ev.key==="Escape"){{setMenu(false);setComm(false);setMore(false);}}}});
  if(ls)ls.addEventListener("change",function(){{
    var v=ls.value==="zh"?"zh":"en";
    try{{localStorage.setItem("wfsim-lang",v);}}catch(e){{}}
    if(routes[v]&&routes[v]!==location.pathname)location.assign(routes[v]+location.hash);
  }});
  document.querySelectorAll("[data-set-lang]").forEach(function(a){{
    a.addEventListener("click",function(){{try{{localStorage.setItem("wfsim-lang",a.getAttribute("data-set-lang"));}}catch(e){{}}}});
  }});
  if(th)th.addEventListener("click",function(){{
    var cur=document.documentElement.getAttribute("data-theme");
    var dark=cur?cur==="dark":!(window.matchMedia&&window.matchMedia("(prefers-color-scheme: light)").matches);
    var next=dark?"light":"dark";
    document.documentElement.setAttribute("data-theme",next);
    try{{localStorage.setItem("wfsim-theme",next);}}catch(e){{}}
  }});
  if(window.matchMedia&&window.matchMedia("(max-width:880px)").matches){{
    document.querySelectorAll(".mech-toc-fold").forEach(function(d){{d.open=false;}});
  }}
}})();</script>"""
    return f"""<!doctype html>
<html lang="{html_lang}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{e(title)} | WFSim</title>
<meta name="description" content="{e(description)}">
<link rel="canonical" href="{e(canonical_url)}">
<link rel="alternate" hreflang="en" href="{e(en_url)}">
<link rel="alternate" hreflang="zh-Hans" href="{e(zh_url)}">
<link rel="alternate" hreflang="x-default" href="{e(en_url)}">
<link rel="alternate" type="text/markdown" href="{e(md_path)}">
<meta property="og:type" content="article">
<meta property="og:site_name" content="WFSim">
<meta property="og:title" content="{e(title)} | WFSim">
<meta property="og:description" content="{e(description)}">
<meta property="og:url" content="{e(canonical_url)}">
<meta property="og:image" content="{e(og_image)}">
{og_dims}<meta name="twitter:card" content="{tw_card}">
<link rel="stylesheet" href="{e(style_href)}">
<link rel="icon" type="image/svg+xml" href="/logo.svg">
{ld_html}<style>{MECH_CSS}</style>
<script>(function(){{try{{var t=localStorage.getItem("wfsim-theme");if(t==="dark"||t==="light")document.documentElement.setAttribute("data-theme",t);}}catch(e){{}}}})();{lang_boot_js}</script>
</head>
<body class="mech-page">
<header class="topbar" id="topbar">
  <div class="topbar-inner">
    <a class="brand" href="/">WF<span>Sim</span></a>
    <button id="menu-toggle" class="ghost-btn menu-toggle" aria-expanded="false" aria-controls="topmenu" aria-label="{lbl_menu}" title="{lbl_menu}">☰</button>
    <div id="topmenu" class="topmenu">
      <nav class="topnav">
        <a class="tnav" href="/weapons">{nav_arsenal}</a>
        <a class="tnav" href="/benchmark">{nav_bench}</a>
        <a class="tnav sel" href="{mech_home}">{nav_mech}</a>
        <a class="tnav" href="/utility/fissures">{nav_utility}</a>
        <div class="tbmore tbgroup" id="community-menu">
          <button id="community-toggle" class="tnav tbmore-btn tbgroup-btn" aria-expanded="false" aria-controls="community-panel" aria-haspopup="true">{nav_comm}</button>
          <div class="tbmore-panel" id="community-panel">
            <a class="tbmenu-link" href="/compute">{lbl_compute}</a>
            <a class="tbmenu-link" href="/contributors">{lbl_contrib}</a>
            <a class="tbmenu-link" href="/community/projects">{lbl_projects}</a>
            <span class="tbmenu-sep"></span>
            <a class="tbmenu-link" href="{method_home}">{nav_method}</a>
            <a class="tbmenu-link" href="https://discord.gg/H4BMqvYFVg" target="_blank" rel="noopener">Discord</a>
            <a class="tbmenu-link" href="https://qm.qq.com/q/uiXrMSTs8S" target="_blank" rel="noopener">{lbl_qq}</a>
            <a class="tbmenu-link" href="/clan">{lbl_clan}<span class="clan-name">WFSim#582</span></a>
            <a class="tbmenu-link" href="https://github.com/magenie33/wfsim" target="_blank" rel="noopener">GitHub</a>
          </div>
        </div>
      </nav>
      <div class="tblinks">
        <a class="sup-link ghost-btn" href="/support" title="{lbl_support_title}" aria-label="{lbl_support}"><svg viewBox="0 0 24 24" width="16" height="16" aria-hidden="true" focusable="false"><path fill="currentColor" d="M12 20.35l-1.32-1.2C6.03 14.92 3 12.17 3 8.79 3 6.03 5.16 3.87 7.92 3.87c1.56 0 3.06.72 4.04 1.86l.04.05.04-.05c.98-1.14 2.48-1.86 4.04-1.86C18.84 3.87 21 6.03 21 8.79c0 3.38-3.03 6.13-7.68 10.37l-1.32 1.19z"/></svg><span class="tbl">{lbl_support}</span></a>
        <div class="tbmore" id="tbmore">
          <button type="button" id="tbmore-toggle" class="ghost-btn tbmore-btn" aria-expanded="false" aria-controls="tbmore-panel" aria-haspopup="true" title="{lbl_settings}" aria-label="{lbl_settings}"><svg viewBox="0 0 24 24" width="16" height="16" aria-hidden="true" focusable="false"><path fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" d="M4 7h10m4 0h2M4 17h4m4 0h8M14 4.5v5M8 14.5v5"/></svg></button>
          <div class="tbmore-panel" id="tbmore-panel">
            <div class="tbmore-row">
              <span class="tbl">{lbl_language}</span>
              <select id="lang-select" class="dd mech-lang-sel" aria-label="Language / 语言"><option value="en"{"" if zh else " selected"}>English</option><option value="zh"{" selected" if zh else ""}>中文</option></select>
            </div>
            <div class="tbmore-row">
              <span class="tbl">{lbl_theme_row}</span>
              <button type="button" id="theme-toggle" class="ghost-btn" title="{lbl_theme}" aria-label="{lbl_theme}">◐</button>
            </div>
          </div>
        </div>
      </div>
    </div>
  </div>
</header>
<main class="mech-wrap">
{body_html}
</main>
<footer class="footer">
  <div class="footer-inner">
    <span>{"WF模拟 是非官方粉丝项目，与 Digital Extremes 无关。" if zh else "WFSim is an unofficial fan project, not affiliated with or endorsed by Digital Extremes."}</span>
    · <a href="/weapons">{nav_arsenal}</a> · <a href="{mech_home}">{nav_mech}</a> · <a href="{method_home}">{nav_method}</a> · <a href="{e(other_href)}" lang="{other_lang}" data-set-lang="{other_code}">{other_lbl}</a> · <a href="{e(md_path)}">Markdown</a>
  </div>
</footer>
{chrome_js}
</body>
</html>
"""


SLOT_LABELS = {
    "primary": ("Primary", "主武器"),
    "secondary": ("Secondary", "副武器"),
    "melee": ("Melee", "近战"),
    "archgun": ("Archgun", "重型枪械"),
    "sentinel": ("Companion", "同伴武器"),
    "exalted": ("Exalted", "显赫武器"),
}


def build_beam_catalog(
    root: Path,
    roster_specs: list[dict],
    wiki_path_fn: Callable[[dict], str],
    weapon_icons: dict,
    zh_weapons: dict,
    lang: str,
    site_url: str,
) -> tuple[str, str]:
    """Generate a collapsible full-roster continuous beam table from data/weapons/."""
    zh = lang == "zh"
    roster_by_id: dict[str, dict] = {}
    for s in roster_specs:
        roster_by_id[s["id"]] = s
        for alt_id in (s.get("inherits"), s.get("transform_group")):
            if alt_id:
                roster_by_id.setdefault(alt_id, s)
    rows: list[dict] = []
    for f in sorted((root / "data" / "weapons").rglob("*.yaml")):
        d = yaml.load(f.read_text(encoding="utf-8"), Loader=YAML_LOADER)
        if not isinstance(d, dict) or not d.get("id"):
            continue
        atk = d.get("attack")
        if not isinstance(atk, dict) or atk.get("trigger") != "held":
            continue
        wid = d["id"]
        parent = d.get("transforms_from") or d.get("inherits") or wid
        target = roster_by_id.get(wid) or roster_by_id.get(parent)
        if not target:
            continue
        tid = target["id"]
        href = wiki_path_fn(target)
        icon = asset_icon_url(weapon_icons.get(wid)) or resolve_icon(target, weapon_icons)
        en_name = d.get("name") or target["name"]
        cn_name = zh_weapons.get(wid) or resolve_zh_name(target, zh_weapons) or en_name
        aliases_txt = search_aliases_for(target)
        # Keep form distinction when an alt-fire shares the base weapon's display name.
        if wid.endswith("_alt") and "(" not in en_name:
            en_name = f"{en_name} (Alt-Fire)"
            cn_name = f"{cn_name}（次要）"
        elif wid.endswith("_beam") and "(" not in en_name:
            en_name = f"{en_name} (Alt-Fire)"
            cn_name = f"{cn_name}（次要射线）"
        display = cn_name if zh else en_name
        slot = target.get("slot", "other")
        slot_lbl = SLOT_LABELS.get(slot, (slot, slot))[1 if zh else 0]
        fr = float(atk.get("fire_rate") or 0)
        ammo = float(atk.get("ammo_cost") or 0.5)
        bm = atk.get("beam") or {}
        ramp = bm.get("ramp") or {}
        floor = d.get("beam_ramp_floor")
        floor = 0.2 if floor is None else float(floor)
        rise = float(ramp.get("rise_seconds") or (0.8 if wid.startswith("panthera") else 0.6))
        first = 1.0 if floor >= 1.0 else floor + (1.0 - floor) * min(1.0, 1.0 / (fr * rise)) if fr > 0 else floor
        rows.append({
            "display": display,
            "search": f"{en_name} {cn_name} {aliases_txt} {slot_lbl}".lower(),
            "href": href,
            "icon": icon,
            "slot": slot_lbl,
            "fr": fr,
            "ammo": ammo,
            "floor": floor,
            "first": first,
        })
    rows.sort(key=lambda r: (r["slot"], r["display"].lower()))

    e = html_mod.escape
    tr_html = []
    md_rows = [
        "",
        "## " + ("附录：全站持续型射线武器完整索引" if zh else "Appendix: Complete Continuous Beam Weapon Index"),
        "",
        "| " + ("武器 | 槽位 | 基础射速 | 每跳弹耗 | 基础下限 → 基础首跳" if zh else "Weapon | Slot | Base FR | Ammo/Tick | Base Floor → Base Tick 1") + " |",
        "| --- | :---: | :---: | :---: | :---: |",
    ]
    for r in rows:
        img = f'<img class="wicon" src="{r["icon"]}" alt="" width="22" height="15" loading="lazy" decoding="async">' if r["icon"] else ""
        floor_txt = "100%" if r["floor"] >= 1.0 else f"{r['floor']*100:.0f}% → {r['first']*100:.1f}%"
        tr_html.append(
            f'<tr data-k="{e(r["search"])}">'
            f'<td><a class="wlink" href="{r["href"]}">{img}<span>{e(r["display"])}</span></a></td>'
            f'<td style="text-align:center">{e(r["slot"])}</td>'
            f'<td style="text-align:center">{r["fr"]:g}</td>'
            f'<td style="text-align:center">{r["ammo"]:g}</td>'
            f'<td style="text-align:center">{floor_txt}</td></tr>'
        )
        md_rows.append(
            f"| [{r['display']}]({site_url}{r['href']}) | {r['slot']} | {r['fr']:g} | {r['ammo']:g} | {floor_txt} |"
        )

    title = f"展开查看全部 {len(rows)} 个持续型射线形态索引（自动同步自 WFSim 武器数据）" if zh else f"Complete Continuous Beam Weapon Index ({len(rows)} modes, generated from WFSim data)"
    ph = "搜索武器名称或槽位…" if zh else "Filter by weapon name or slot…"
    hdr = ("武器", "槽位", "基础射速", "每跳弹耗", "基础下限 → 基础首跳") if zh else ("Weapon", "Slot", "Base FR", "Ammo/Tick", "Base Floor → Tick 1")
    html = f"""<details class="mech-catalog" id="full-beam-index">
<summary>{title}</summary>
<div class="mech-cat-body">
<input class="mech-filter" type="search" placeholder="{ph}" aria-label="{ph}" data-cat-filter="beam">
<div class="mech-table-wrap"><table class="mech-table"><thead><tr><th>{hdr[0]}</th><th style="text-align:center">{hdr[1]}</th><th style="text-align:center">{hdr[2]}</th><th style="text-align:center">{hdr[3]}</th><th style="text-align:center">{hdr[4]}</th></tr></thead><tbody data-cat-rows="beam">{"".join(tr_html)}</tbody></table></div>
</div>
</details>
<script>(function(){{
  var inp=document.querySelector('[data-cat-filter="beam"]');
  if(!inp)return;
  inp.addEventListener("input",function(){{
    var q=inp.value.trim().toLowerCase();
    document.querySelectorAll('[data-cat-rows="beam"] tr').forEach(function(tr){{
      tr.style.display=!q||tr.getAttribute("data-k").indexOf(q)!==-1?"":"none";
    }});
  }});
}})();</script>"""
    return html, "\n".join(md_rows) + "\n"


def build_weakness_catalog(
    roster_specs: list[dict],
    wiki_path_fn: Callable[[dict], str],
    weapon_icons: dict,
    zh_weapons: dict,
    lang: str,
    site_url: str,
) -> tuple[str, str]:
    """Generate a collapsible full-roster native weakpoint (W) tier index from data/weapons/."""
    zh = lang == "zh"
    tiers: dict[float, list[dict]] = {}
    melee_list: list[dict] = []
    for s in roster_specs:
        wb = s.get("weakness_bonus")
        if wb is None:
            continue
        w = round(float(wb), 2)
        wid = s["id"]
        en_name = s["name"]
        cn_name = resolve_zh_name(s, zh_weapons) or en_name
        aliases_txt = search_aliases_for(s)
        item = {
            "display": cn_name if zh else en_name,
            "search": f"{en_name} {cn_name} {aliases_txt} w={w}".lower(),
            "href": wiki_path_fn(s),
            "icon": resolve_icon(s, weapon_icons),
        }
        if s.get("slot") == "melee" and w == 0.0:
            melee_list.append(item)
        else:
            tiers.setdefault(w, []).append(item)

    e = html_mod.escape
    firearm_total = sum(len(v) for v in tiers.values())
    melee_list.sort(key=lambda x: x["display"].lower())
    blocks_html: list[str] = []
    md_lines = [
        "",
        "## " + ("附录：全站武器原生弱点加成 W 完整索引" if zh else "Appendix: Complete Weapon Native Weakpoint (W) Index"),
        "",
    ]

    for w in sorted(tiers.keys()):
        items = sorted(tiers[w], key=lambda x: x["display"].lower())
        net = 2.0 / (1.0 + w)
        if zh:
            heading = f"W = {w:.1f}（常规人形净倍率 {net:.2f}× · {len(items)} 把非近战武器" + (f" + 全部 {len(melee_list)} 把近战" if w == 0.0 else "") + "）"
        else:
            heading = f"W = {w:.1f} (Humanoid net {net:.2f}× · {len(items)} non-melee" + (f" + all {len(melee_list)} melee" if w == 0.0 else "") + ")"
        chips = "".join(
            f'<a class="mech-chip" data-k="{e(it["search"])}" href="{it["href"]}">'
            + (f'<img class="wicon" src="{it["icon"]}" alt="" width="22" height="15" loading="lazy" decoding="async">' if it["icon"] else "")
            + f'<span>{e(it["display"])}</span></a>'
            for it in items
        )
        sub = ""
        if w == 0.0 and melee_list:
            m_chips = "".join(
                f'<a class="mech-chip" data-k="{e(it["search"])}" href="{it["href"]}">'
                + (f'<img class="wicon" src="{it["icon"]}" alt="" width="22" height="15" loading="lazy" decoding="async">' if it["icon"] else "")
                + f'<span>{e(it["display"])}</span></a>'
                for it in melee_list
            )
            m_lbl = f"展开全部 {len(melee_list)} 把近战武器（全部为 W = 0.0）" if zh else f"Show all {len(melee_list)} melee weapons (all W = 0.0)"
            sub = f'<details class="mech-subcat" data-melee-sub><summary>{m_lbl}</summary><div class="mech-tier-grid" style="margin-top:8px">{m_chips}</div></details>'
        blocks_html.append(f'<div class="mech-tier" data-w-tier><h4>{heading}</h4><div class="mech-tier-grid">{chips}</div>{sub}</div>')
        md_lines.append(f"### {heading}")
        md_lines.append("")
        md_lines.append(", ".join(f"[{it['display']}]({site_url}{it['href']})" for it in items))
        md_lines.append("")

    title = (
        f"展开查看全站武器原生弱点 W 完整索引（{firearm_total} 把非近战 + {len(melee_list)} 把近战，自动同步自 WFSim 数据）"
        if zh
        else f"Complete Weapon Native Weakpoint (W) Index ({firearm_total} non-melee + {len(melee_list)} melee, generated from WFSim data)"
    )
    ph = "输入任意中英文武器名快速查 W 档位…" if zh else "Filter any weapon name to look up its W tier…"
    html = f"""<details class="mech-catalog" id="full-weakness-index">
<summary>{title}</summary>
<div class="mech-cat-body">
<input class="mech-filter" type="search" placeholder="{ph}" aria-label="{ph}" data-cat-filter="weakness">
{"".join(blocks_html)}
</div>
</details>
<script>(function(){{
  var inp=document.querySelector('[data-cat-filter="weakness"]');
  if(!inp)return;
  inp.addEventListener("input",function(){{
    var q=inp.value.trim().toLowerCase();
    document.querySelectorAll('[data-w-tier]').forEach(function(tier){{
      var any=false;
      tier.querySelectorAll('.mech-chip').forEach(function(a){{
        var ok=!q||a.getAttribute("data-k").indexOf(q)!==-1;
        a.style.display=ok?"":"none";
        if(ok)any=true;
      }});
      tier.style.display=any?"":"none";
      var sub=tier.querySelector('[data-melee-sub]');
      if(sub&&q){{
        var mHit=false;
        sub.querySelectorAll('.mech-chip').forEach(function(a){{if(a.style.display!=="none")mHit=true;}});
        sub.open=mHit;
      }}
    }});
  }});
}})();</script>"""
    return html, "\n".join(md_lines) + "\n"


def build_extra_hit_catalog(
    root: Path,
    roster_specs: list[dict],
    wiki_path_fn: Callable[[dict], str],
    weapon_icons: dict,
    zh_weapons: dict,
    lang: str,
    site_url: str,
) -> tuple[str, str]:
    """Generate a collapsible full-roster hidden IPS panel index from docs/mechanics/extra_hit_reads.yaml."""
    zh = lang == "zh"
    roster_by_id: dict[str, dict] = {}
    for s in roster_specs:
        roster_by_id[s["id"]] = s
        for alt_id in (s.get("inherits"), s.get("transform_group")):
            if alt_id:
                roster_by_id.setdefault(alt_id, s)
    raw = yaml.load((root / "docs" / "mechanics" / "extra_hit_reads.yaml").read_text(encoding="utf-8"), Loader=YAML_LOADER)
    entries = raw.get("entries", []) if isinstance(raw, dict) else []

    mode_labels = {
        "base": ("Base", "普通"),
        "incarnon": ("Incarnon", "灵化"),
        "incarnon_radial": ("Incarnon Explosion", "灵化爆炸"),
        "alt_fire": ("Alt-Fire", "次要"),
        "charged": ("Charged", "蓄力"),
        "radial": ("Explosion", "爆炸"),
        "semi_auto": ("Semi-Auto", "半自动"),
        "throw": ("Throw", "投掷"),
        "aimed": ("Aimed", "瞄准"),
        "cold": ("Cold Quill", "冰镖"),
        "electricity": ("Electric Quill", "电镖"),
        "heat": ("Heat Quill", "火镖"),
    }
    cat_order = [
        ("custom", "Custom Inherited Hidden IPS", "自定义继承隐藏占比"),
        ("pure_impact", "Pure Impact (100% / 0% / 0%)", "纯冲击（100% / 0% / 0%）"),
        ("zero", "Pure Elemental — 0% Physical (0% / 0% / 0%)", "纯元素零物理（0% / 0% / 0%）"),
        ("pure_slash", "Pure Slash (0% / 0% / 100%)", "纯切割（0% / 0% / 100%）"),
        ("pure_puncture", "Pure Puncture (0% / 100% / 0%)", "纯穿刺（0% / 100% / 0%）"),
        ("even", "Default Equal Thirds (33.3% / 33.3% / 33.3%)", "默认三等分模板（33.3% / 33.3% / 33.3%）"),
    ]

    def fmt_ips(triple: list[float]) -> str:
        return " / ".join(f"{v * 100:.1f}%".replace(".0%", "%") for v in triple)

    grouped: dict[str, list[dict]] = {k: [] for k, _, _ in cat_order}
    distinct_weapons: set[str] = set()
    for ent in entries:
        wid = ent["weapon_id"]
        target = roster_by_id.get(wid)
        if not target:
            continue
        distinct_weapons.add(wid)
        href = wiki_path_fn(target)
        icon = asset_icon_url(weapon_icons.get(wid)) or resolve_icon(target, weapon_icons)
        en_name = target["name"]
        cn_name = zh_weapons.get(wid) or resolve_zh_name(target, zh_weapons) or en_name
        aliases_txt = search_aliases_for(target)
        mode_key = ent.get("mode")
        mode_en, mode_zh = mode_labels.get(mode_key, (mode_key or "—", mode_key or "—")) if mode_key else ("—", "—")
        slot = ent.get("slot") or target.get("slot", "primary")
        slot_lbl = SLOT_LABELS.get(slot, (slot, slot))[1 if zh else 0]
        cat_k = ent.get("category", "custom")
        grouped.setdefault(cat_k, []).append({
            "display": cn_name if zh else en_name,
            "mode": mode_zh if zh else mode_en,
            "slot": slot_lbl,
            "href": href,
            "icon": icon,
            "card": fmt_ips(ent["card_ips"]),
            "hidden": fmt_ips(ent["hidden_ips"]),
            "search": f"{en_name} {cn_name} {aliases_txt} {mode_en} {mode_zh} {slot_lbl} {cat_k}".lower(),
        })

    e = html_mod.escape
    total_modes = sum(len(v) for v in grouped.values())
    hdr = (
        ("武器", "形态", "槽位", "卡面物理 (冲/穿/切)", "隐藏读取 (冲/穿/切)")
        if zh
        else ("Weapon", "Mode", "Slot", "Card IPS (I/P/S)", "Hidden IPS (I/P/S)")
    )
    sections_html: list[str] = []
    md_lines = [
        "",
        "## " + ("附录：全武器隐藏物理面板错位完整索引" if zh else "Appendix: Complete Weapon Hidden Physical Panel Index"),
        "",
    ]

    for cat_k, en_lbl, zh_lbl in cat_order:
        rows = sorted(grouped.get(cat_k, []), key=lambda r: (r["display"].lower(), r["mode"]))
        if not rows:
            continue
        heading = f"{zh_lbl if zh else en_lbl}（{len(rows)}）" if zh else f"{en_lbl} ({len(rows)})"
        tr_html = []
        md_lines.append(f"### {heading}")
        md_lines.append("")
        md_lines.append(f"| {hdr[0]} | {hdr[1]} | {hdr[2]} | {hdr[3]} | {hdr[4]} |")
        md_lines.append("| --- | :---: | :---: | :---: | :---: |")
        for r in rows:
            img = f'<img class="wicon" src="{r["icon"]}" alt="" width="22" height="15" loading="lazy" decoding="async">' if r["icon"] else ""
            tr_html.append(
                f'<tr data-k="{e(r["search"])}">'
                f'<td><a class="wlink" href="{r["href"]}">{img}<span>{e(r["display"])}</span></a></td>'
                f'<td style="text-align:center">{e(r["mode"])}</td>'
                f'<td style="text-align:center">{e(r["slot"])}</td>'
                f'<td style="text-align:center">{e(r["card"])}</td>'
                f'<td style="text-align:center"><strong>{e(r["hidden"])}</strong></td></tr>'
            )
            md_lines.append(f"| [{r['display']}]({site_url}{r['href']}) | {r['mode']} | {r['slot']} | {r['card']} | {r['hidden']} |")
        md_lines.append("")
        table = (
            f'<div class="mech-table-wrap"><table class="mech-table"><thead><tr>'
            f'<th>{hdr[0]}</th><th style="text-align:center">{hdr[1]}</th><th style="text-align:center">{hdr[2]}</th>'
            f'<th style="text-align:center">{hdr[3]}</th><th style="text-align:center">{hdr[4]}</th>'
            f'</tr></thead><tbody>{"".join(tr_html)}</tbody></table></div>'
        )
        if cat_k == "even":
            sub_lbl = f"展开全部 {len(rows)} 个默认三等分（33.3% / 33.3% / 33.3%）形态" if zh else f"Show all {len(rows)} default equal-thirds (33.3% / 33.3% / 33.3%) modes"
            sections_html.append(
                f'<div class="mech-tier" data-eh-group><details class="mech-subcat" data-eh-even><summary>{sub_lbl}</summary>{table}</details></div>'
            )
        else:
            sections_html.append(f'<div class="mech-tier" data-eh-group><h4>{e(heading)}</h4>{table}</div>')

    title = (
        f"展开查看全部 {total_modes} 个隐藏物理面板错位形态（覆盖 {len(distinct_weapons)} 把武器）"
        if zh
        else f"Complete Hidden Physical Panel Mismatch Index ({total_modes} modes across {len(distinct_weapons)} weapons)"
    )
    ph = "搜索中英文武器名、形态或槽位…" if zh else "Filter by weapon name, mode, or slot…"
    html = f"""<details class="mech-catalog" id="full-extra-hit-index">
<summary>{title}</summary>
<div class="mech-cat-body">
<input class="mech-filter" type="search" placeholder="{ph}" aria-label="{ph}" data-cat-filter="extra-hit">
{"".join(sections_html)}
</div>
</details>
<script>(function(){{
  var inp=document.querySelector('[data-cat-filter="extra-hit"]');
  if(!inp)return;
  inp.addEventListener("input",function(){{
    var q=inp.value.trim().toLowerCase();
    document.querySelectorAll('[data-eh-group]').forEach(function(grp){{
      var any=false;
      grp.querySelectorAll('tbody tr').forEach(function(tr){{
        var ok=!q||tr.getAttribute("data-k").indexOf(q)!==-1;
        tr.style.display=ok?"":"none";
        if(ok)any=true;
      }});
      grp.style.display=any?"":"none";
      var sub=grp.querySelector('[data-eh-even]');
      if(sub&&q){{sub.open=any;}}
    }});
  }});
}})();</script>"""
    return html, "\n".join(md_lines) + "\n"


def ship_mechanics(
    root: Path,
    app_dir: Path,
    site_url: str,
    style_href: str,
    roster_specs: list[dict],
    wiki_path_fn: Callable[[dict], str],
    put_fn: Callable[[Path, str], None],
    og_card_fn: Callable[[Path, str, str | None, str, str], bool] | None = None,
) -> tuple[list[str], list[dict]]:
    """Build /mechanics and /mechanics/zh index + article pages and .md twins."""
    cat = load_catalog(root)
    linkers = build_weapon_linkers(root, roster_specs, wiki_path_fn)
    assets_raw = yaml.load((root / "data" / "assets.yaml").read_text(encoding="utf-8"), Loader=YAML_LOADER)
    weapon_icons = assets_raw.get("weapons", {}) if isinstance(assets_raw, dict) else {}
    zh_raw = yaml.load((root / "data" / "i18n" / "zh" / "names.yaml").read_text(encoding="utf-8"), Loader=YAML_LOADER)
    zh_weapons = zh_raw.get("weapons", {}) if isinstance(zh_raw, dict) else {}
    articles = cat["articles"]
    urls: list[str] = []
    meta_entries: list[dict] = []

    for lang in ("en", "zh"):
        prefix = "/mechanics" if lang == "en" else "/mechanics/zh"
        idx_meta = cat["index"][lang]
        cards_html: list[str] = []
        idx_md_lines = [
            f"# {idx_meta['title']}",
            "",
            idx_meta["description"],
            "",
        ]
        for art in articles:
            slug = art["slug"]
            loc = art[lang]
            art_path = f"{prefix}/{slug}"
            en_art_url = f"{site_url}/mechanics/{slug}"
            zh_art_url = f"{site_url}/mechanics/zh/{slug}"
            art_url = en_art_url if lang == "en" else zh_art_url
            md_twin_path = f"{art_path}.md"

            raw_md = (root / "docs" / "mechanics" / loc["source"]).read_text(encoding="utf-8")
            cat_html, cat_md = "", ""
            if art.get("catalog") == "beam-roster":
                cat_html, cat_md = build_beam_catalog(
                    root, roster_specs, wiki_path_fn, weapon_icons, zh_weapons, lang, site_url
                )
            elif art.get("catalog") == "weakness-tiers":
                cat_html, cat_md = build_weakness_catalog(
                    roster_specs, wiki_path_fn, weapon_icons, zh_weapons, lang, site_url
                )
            elif art.get("catalog") == "extra-hit-reads":
                cat_html, cat_md = build_extra_hit_catalog(
                    root, roster_specs, wiki_path_fn, weapon_icons, zh_weapons, lang, site_url
                )
            alt_art_url = zh_art_url if lang == "en" else en_art_url
            md_meta_hdr = (
                f"> 出处：WF模拟（WFSim）机制参考 | 原文：{art_url} | 更新：{art['updated']} | English：{alt_art_url} | 引用说明：{site_url}/reuse\n\n"
                if lang == "zh"
                else f"> Source: WFSim Mechanics Reference | Canonical: {art_url} | Updated: {art['updated']} | 中文: {alt_art_url} | Reuse: {site_url}/reuse\n\n"
            )
            linked_md = md_meta_hdr + link_markdown_body(raw_md, linkers[lang], site_url) + cat_md
            put_fn(app_dir / md_twin_path.lstrip("/"), linked_md)

            w_kind = art.get("widget")
            if w_kind == "magnetic-break":
                widget, w_anchor = magnetic_widget_html(lang), "magnetic"
            elif w_kind == "extra-hit":
                widget, w_anchor = extra_hit_widget_html(lang), "hidden-ips"
            else:
                widget, w_anchor = "", ""
            body_html, toc, seen_weapons = render_markdown_html(
                raw_md, linkers[lang], widget_html=widget, widget_anchor=w_anchor
            )
            if cat_html:
                body_html += "\n" + cat_html
                cat_ids = {
                    "beam-roster": "full-beam-index",
                    "weakness-tiers": "full-weakness-index",
                    "extra-hit-reads": "full-extra-hit-index",
                }
                cat_id = cat_ids.get(art.get("catalog"), "full-weapon-index")
                cat_toc_lbl = "全武器索引表" if lang == "zh" else "Full Weapon Index"
                toc.append((2, cat_id, cat_toc_lbl))

            toc_html = "".join(
                f'<li class="l{lvl}"><a href="#{hid}">{html_mod.escape(lbl)}</a></li>'
                for lvl, hid, lbl in toc
            )
            wlist_html = "".join(
                f'<a href="{href}">'
                + (f'<img class="wicon" src="{icon}" alt="" width="22" height="15" loading="lazy" decoding="async">' if icon else "")
                + f"{html_mod.escape(name)}</a>"
                for href, (name, icon) in list(seen_weapons.items())[:28]
            )
            cite_raw = f"<ref>[{en_art_url} WFSim Mechanics: {art['en']['title']}], updated {art['updated']}.</ref>"
            lbl_toc = "本页目录" if lang == "zh" else "On This Page"
            lbl_weapons = f"文中武器 ({len(seen_weapons)})" if lang == "zh" else f"Weapons Referenced ({len(seen_weapons)})"
            lbl_updated = f"更新日期：{art['updated']}" if lang == "zh" else f"Updated {art['updated']}"
            lbl_copy_url = "复制链接" if lang == "zh" else "Copy link"
            lbl_copy_ai = "复制全文" if lang == "zh" else "Copy full text"
            lbl_copied_ai = "已复制" if lang == "zh" else "Copied"
            lbl_copy_ref = "Wiki 引用" if lang == "zh" else "Wiki <ref>"
            lbl_copied = "已复制" if lang == "zh" else "Copied"
            ai_hdr = (
                f"出处：WF模拟（WFSim）机制参考 · {art_url} · 更新 {art['updated']}\n\n"
                if lang == "zh"
                else f"Source: WFSim Mechanics Reference · {art_url} · Updated {art['updated']}\n\n"
            )
            calc_anchors = {"magnetic-break": "#magnetic-calculator", "extra-hit": "#extra-hit-calculator"}
            calc_anchor = calc_anchors.get(art.get("widget"), "")
            calc_line = (
                (f"在线试算器：{art_url}{calc_anchor}\n" if lang == "zh" else f"Interactive calculator: {art_url}{calc_anchor}\n")
                if calc_anchor
                else ""
            )
            ai_ftr = (
                f"\n---\n{calc_line}原文与完整武器索引：{art_url} ｜ {site_url}\n"
                if lang == "zh"
                else f"\n---\n{calc_line}Canonical reference & full weapon index: {art_url} | {site_url}\n"
            )

            share_script = f"""<script>(function(){{
  var okTxt={json.dumps(lbl_copied, ensure_ascii=False)};
  var aiOkTxt={json.dumps(lbl_copied_ai, ensure_ascii=False)};
  var aiHdr={json.dumps(ai_hdr, ensure_ascii=False)};
  var aiFtr={json.dumps(ai_ftr, ensure_ascii=False)};
  var mdPath={json.dumps(md_twin_path)};
  var mdCache=null;
  function cp(text,btn,label){{
    var done=function(){{var old=btn.textContent;btn.textContent=label||okTxt;setTimeout(function(){{btn.textContent=old;}},1600);}};
    if(navigator.clipboard&&navigator.clipboard.writeText){{navigator.clipboard.writeText(text).then(done);}}
    else{{var ta=document.createElement("textarea");ta.value=text;document.body.appendChild(ta);ta.select();try{{document.execCommand("copy");done();}}finally{{document.body.removeChild(ta);}}}}
  }}
  function cleanForAi(md){{
    var cut=md.indexOf("\\n## Appendix:");
    if(cut<0)cut=md.indexOf("\\n## 附录：");
    var body=(cut>0?md.slice(0,cut):md).replace(/^> (?:Source:|出处：)[^\\n]*\\n+/,"").trim();
    return aiHdr+body+aiFtr;
  }}
  document.querySelectorAll("[data-copy]").forEach(function(b){{
    b.addEventListener("click",function(){{cp(b.getAttribute("data-copy"),b);}});
  }});
  document.querySelectorAll("[data-copy-ai]").forEach(function(b){{
    b.addEventListener("click",function(){{
      if(mdCache){{cp(mdCache,b,aiOkTxt);return;}}
      fetch(mdPath).then(function(r){{return r.text();}}).then(function(t){{
        mdCache=cleanForAi(t);
        cp(mdCache,b,aiOkTxt);
      }}).catch(function(){{cp(aiHdr+location.href+aiFtr,b,aiOkTxt);}});
    }});
  }});
  document.querySelectorAll(".mech-anchor").forEach(function(a){{
    a.addEventListener("click",function(){{
      var u=location.origin+location.pathname+a.getAttribute("href");
      if(navigator.clipboard&&navigator.clipboard.writeText){{
        navigator.clipboard.writeText(u).then(function(){{
          a.textContent="✓";
          setTimeout(function(){{a.textContent="#";}},1200);
        }});
      }}
    }});
  }});
}})();</script>"""

            article_body = f"""<div class="mech-layout">
<article class="mech-article">
  <div class="mech-crumb"><a href="{prefix}">{"机制" if lang == "zh" else "Mechanics"}</a> / <span>{html_mod.escape(loc["short_title"])}</span></div>
  <h1>{html_mod.escape(loc["title"])}</h1>
  <div class="mech-meta"><span>{lbl_updated}</span><span>{html_mod.escape(art["category"][lang])}</span><button type="button" class="mech-btn" data-copy="{html_mod.escape(art_url, quote=True)}">{lbl_copy_url}</button><button type="button" class="mech-btn" data-copy-ai>{lbl_copy_ai}</button></div>
  {body_html}
</article>
<aside class="mech-aside">
  <div class="mech-box"><details class="mech-toc-fold" open><summary>{lbl_toc}</summary><ul class="mech-toc">{toc_html}</ul></details></div>
  <div class="mech-box"><details class="mech-toc-fold" open><summary>{lbl_weapons}</summary><div class="mech-wlist">{wlist_html}</div></details></div>
  <div class="mech-aside-links"><button type="button" data-copy="{html_mod.escape(cite_raw, quote=True)}">{lbl_copy_ref}</button><span>·</span><a href="{md_twin_path}">Markdown</a></div>
</aside>
</div>{share_script}"""

            card_rel = f"og/mechanics-{slug}.png" if lang == "en" else f"og/mechanics-zh-{slug}.png"
            card_main = art["en"]["short_title"] if lang == "en" else art["zh"]["short_title"]
            card_sub = art["zh"]["short_title"] if lang == "en" else art["en"]["short_title"]
            card_facts = f"WFSim {'机制参考' if lang == 'zh' else 'Mechanics'} · {art['category'][lang]}"
            card_stats = loc.get("card_stats") or loc["description"]
            drew_card = bool(og_card_fn and og_card_fn(app_dir / card_rel, card_main, card_sub, card_facts, card_stats))
            art_og_img = f"{site_url}/{card_rel}" if drew_card else f"{site_url}/logo.svg"

            ld_blocks: list[dict] = [
                {
                    "@context": "https://schema.org",
                    "@type": "TechArticle",
                    "headline": loc["title"],
                    "description": loc["description"],
                    "inLanguage": "zh-Hans" if lang == "zh" else "en",
                    "dateModified": art["updated"],
                    "url": art_url,
                    "author": {"@type": "Organization", "name": "WFSim", "url": f"{site_url}/"},
                    "publisher": {"@type": "Organization", "name": "WFSim", "url": f"{site_url}/"},
                    "about": {"@type": "VideoGame", "name": "Warframe"},
                }
            ]
            if loc.get("faq"):
                ld_blocks.append({
                    "@context": "https://schema.org",
                    "@type": "FAQPage",
                    "mainEntity": [
                        {
                            "@type": "Question",
                            "name": item["q"],
                            "acceptedAnswer": {"@type": "Answer", "text": item["a"]},
                        }
                        for item in loc["faq"]
                    ],
                })

            page_html = page_shell(
                lang=lang,
                title=loc["title"],
                description=loc["description"],
                canonical_url=art_url,
                en_url=en_art_url,
                zh_url=zh_art_url,
                md_path=md_twin_path,
                style_href=style_href,
                og_image=art_og_img,
                has_og_card=drew_card,
                ld_blocks=ld_blocks,
                body_html=article_body,
            )
            put_fn(app_dir / art_path.lstrip("/") / "index.html", page_html)
            urls.append(art_url)

            cards_html.append(
                f'<a class="mech-card" href="{art_path}">'
                f'<h2>{html_mod.escape(loc["title"])}</h2>'
                f'<p>{html_mod.escape(loc["description"])}</p>'
                f'<div class="mech-card-meta"><span>{html_mod.escape(art["category"][lang])}</span>'
                f'<span>{art["updated"]}</span></div></a>'
            )
            idx_md_lines.append(f"- [{loc['title']}]({site_url}{md_twin_path}): {loc['description']}")
            if lang == "en":
                meta_entries.append({
                    "slug": slug,
                    "title": loc["title"],
                    "description": loc["description"],
                    "md_url": f"{site_url}{md_twin_path}",
                    "html_url": art_url,
                    "queries": loc.get("queries", []),
                    "weapons_linked": len(seen_weapons),
                })

        idx_url = f"{site_url}{prefix}"
        idx_md_path = f"{prefix}.md"
        put_fn(app_dir / idx_md_path.lstrip("/"), "\n".join(idx_md_lines) + "\n")
        idx_body = (
            f'<div class="mech-head"><h1>{html_mod.escape(idx_meta["title"])}</h1>'
            f'<p>{html_mod.escape(idx_meta["description"])}</p></div>'
            f'<div class="mech-cards">{"".join(cards_html)}</div>'
        )
        idx_ld = [{
            "@context": "https://schema.org",
            "@type": "CollectionPage",
            "name": idx_meta["title"],
            "description": idx_meta["description"],
            "inLanguage": "zh-Hans" if lang == "zh" else "en",
            "url": idx_url,
        }]
        idx_card_rel = "og/mechanics.png" if lang == "en" else "og/mechanics-zh.png"
        idx_card_main = idx_meta.get("card_title") or idx_meta["title"]
        idx_card_sub = cat["index"]["zh" if lang == "en" else "en"].get("card_title")
        idx_card_facts = "Warframe Mechanics Reference · WFSim" if lang == "en" else "Warframe 机制参考 · WFSim"
        idx_card_stats = idx_meta.get("card_stats") or idx_meta["description"]
        drew_idx = bool(og_card_fn and og_card_fn(app_dir / idx_card_rel, idx_card_main, idx_card_sub, idx_card_facts, idx_card_stats))
        idx_og_img = f"{site_url}/{idx_card_rel}" if drew_idx else f"{site_url}/logo.svg"
        idx_html = page_shell(
            lang=lang,
            title=idx_meta["title"],
            description=idx_meta["description"],
            canonical_url=idx_url,
            en_url=f"{site_url}/mechanics",
            zh_url=f"{site_url}/mechanics/zh",
            md_path=idx_md_path,
            style_href=style_href,
            og_image=idx_og_img,
            has_og_card=drew_idx,
            ld_blocks=idx_ld,
            body_html=idx_body,
        )
        put_fn(app_dir / prefix.lstrip("/") / "index.html", idx_html)
        urls.append(idx_url)

    return urls, meta_entries


if __name__ == "__main__":
    import argparse
    import sys

    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import build_site_app as bsa

    ap = argparse.ArgumentParser(description="Build /mechanics static pages standalone for preview or tests.")
    ap.add_argument("--out", default=str(Path(__file__).resolve().parent.parent / "target" / "mechanics-preview"))
    args = ap.parse_args()
    out_dir = Path(args.out)
    out_dir.mkdir(parents=True, exist_ok=True)
    # Copy style.css, logo.svg, and referenced same-origin weapon icons for standalone preview.
    static = bsa.STATIC
    (out_dir / "style.css").write_bytes((static / "style.css").read_bytes())
    (out_dir / "logo.svg").write_bytes((static / "logo.svg").read_bytes())
    urls, entries = ship_mechanics(
        bsa.ROOT, out_dir, bsa.SITE, "/style.css", bsa.roster(), bsa.wiki_path, bsa.put, og_card_fn=bsa.og_card
    )
    src_img = bsa.ROOT / "site" / "img"
    if src_img.is_dir():
        dst_img = out_dir / "img"
        dst_img.mkdir(parents=True, exist_ok=True)
        for html_file in out_dir.rglob("index.html"):
            for m in re.finditer(r'src="/img/([^"]+)"', html_file.read_text(encoding="utf-8")):
                fname = m.group(1)
                fsrc = src_img / fname
                fdst = dst_img / fname
                if fsrc.exists() and not fdst.exists():
                    fdst.write_bytes(fsrc.read_bytes())
    print(f"Built {len(urls)} mechanics pages into {out_dir}")
    for ent in entries:
        print(f"  {ent['slug']}: {ent['weapons_linked']} distinct weapons auto-linked")
