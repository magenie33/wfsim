// ---- HEADLESS DRAWING ---------------------------------------------------------
//
// The headless part's drawings: a speaker's words, a mode's name, a board row as
// a build, a build as a card, the long image and an appraisal's replay — one for
// the page and every surface with no page. The rule is 87-headless.js's: no DOM
// and no page global; `mcp/headless.js` is this part and that one, joined.

/// One optimizer result as a board submission, with its captured build context.
function headlessBoardPayloadFromResult(res, ctx) {
  const exilus = res.exilus && res.exilus !== "none" ? res.exilus : undefined;
  const isRiven = id => typeof id === "string" && id.startsWith("riven:");
  const riven = (res.mods || []).find(isRiven) || "-";
  const mods = (res.mods || []).filter(id => !exilus || id !== exilus).map(id => isRiven(id) ? "riven" : id);
  if (ctx.stance && !mods.includes(ctx.stance)) mods.push(ctx.stance);
  const arcs = Array.isArray(res.arcane) ? res.arcane : res.arcane == null ? [] : [res.arcane];
  const parts = res.assembly || (res.replay || {}).assembly || ctx;
  return { benchmark: ctx.benchmark || undefined, weapon: ctx.weapon, mode: res.mode || ctx.mode, mods,
    ...(ctx.rivens?.[riven] || { riven_pos: [], riven_neg: "" }),
    evolutions: (res.evolutions || []).slice(), arcanes: arcs.filter(id => id && id !== "none"),
    valence: res.valence || ctx.valence, exilus, grip: parts.grip, loader: parts.loader, link: parts.link, wielder: res.replay?.wielder || ctx.wielder || undefined };
}

// ---- words, for a surface with no page ---------------------------------------
//
// A SPEAKER is what a drawing needs to say anything: `{ meta, t, tf, dt, zone }`
// — `meta` with its names in the reader's language (`headlessApplyNames`), `t` a
// UI string, `tf` an engine-generated line, `dt` a damage type, `zone` the
// reader's clock (absent: this machine's). The page's is
// `tr`/`tf`/`DT` over its own `META`; one with no page builds the same from
// `/api/meta` and `/api/i18n` (`headlessSpeaker`).

/// A locale's NAME for `id` in table `table`, or the English one.
const headlessLN = (i18n, table, id, en) => (i18n && i18n[table] && i18n[table][id]) || en;

/// A modular weapon's label identifies its slot or declared Zaw class.
function headlessWeaponEntryName(meta, w, translate = (s) => s) {
  if (!w) return "";
  const shared = w.assembly?.kind === "kitgun" || (meta?.weapons || []).some((x) => x.name === w.name && x.slot !== w.slot);
  const slot = { primary: "Primary", secondary: "Secondary" }[w.slot] || w.slot;
  const suffix = shared ? ` (${translate(slot)})` : "";
  return suffix && !w.name.endsWith(suffix) ? w.name + suffix : w.name;
}

/// Bare modular family names are candidates, never complete weapon inputs.
function headlessWeaponAliases(w, locales = []) {
  const names = [...new Set([w.name, w.name_en, ...locales.map((l) => l?.weapons?.[w.id])].filter(Boolean))];
  const kind = w.assembly?.kind;
  const stem = (n) => n.split(/\s*[(（]/)[0];
  const incomplete = kind ? [...new Set([...names.map(stem), w.assembly.family || w.assembly.chamber].filter(Boolean))] : [];
  const complete = new Set([w.id]);
  if (kind === "kitgun") {
    const slot = w.slot === "secondary" ? "Secondary" : "Primary";
    const aliases = slot === "Secondary" ? ["副手", "副武器", "次要武器"] : ["主手", "主武器", "主要武器"];
    const qualifiers = [slot, `${slot} Weapon`, ...aliases, ...locales.map((l) => l?.ui?.[slot]).filter(Boolean)];
    for (const name of names) for (const suffix of qualifiers) {
      complete.add(`${stem(name)} ${suffix}`);
      complete.add(`${stem(name)} (${suffix})`);
    }
  } else {
    for (const name of names) {
      complete.add(name);
      if (kind === "zaw") complete.add(name.replace(/[()（）]/g, ""));
    }
    if (kind === "zaw") {
      const suffix = w.assembly.handedness === "two_handed" ? ["Two Handed", "双手"] : ["One Handed", "单手"];
      for (const name of names) for (const q of suffix) complete.add(`${stem(name)} ${q}`);
    }
  }
  return { complete: [...complete], incomplete };
}

/// NAMES IN THE READER'S LANGUAGE, written into `meta` in place: every entity
/// keeps its English one as `name_en`, which URLs and wiki links are built from.
function headlessApplyNames(meta, i18n) {
  if (!i18n) return;
  const over = (x, table) => { x.name_en = x.name; x.name = headlessLN(i18n, table, x.id, x.name); };
  for (const w of meta.weapons || []) {
    over(w, "weapons");
    for (const key of ["grips", "loaders", "links"]) for (const p of (w.assembly || {})[key] || []) {
      p.name_en = p.name;
      p.name = (i18n.ui || {})[p.name] || p.name;
    }
    for (const t of w.evolutions || []) for (const o of t.options || []) over(o, "evolutions");
  }
  for (const f of meta.warframes || []) over(f, "warframes");
  for (const f of meta.frames || []) over(f, "warframes");
  for (const e of meta.enemies || []) over(e, "enemies");
  for (const c of meta.companions || []) over(c, "companions");
  for (const pool of Object.values(meta.mod_pools || {})) for (const m of pool) over(m, "mods");
  for (const a of meta.arcanes || []) over(a, "arcanes");
}

/// A DAMAGE TYPE'S NAME. The English fallback is capitalised: callers arrive
/// with "Void" off the wire or "void" off a yaml token, and one answer is owed.
const headlessDT = (i18n, ty) => {
  const k = String(ty).toLowerCase();
  const fallback = k.split("_").map((w) => w.charAt(0).toUpperCase() + w.slice(1)).join(" ");
  return headlessLN(i18n, "damage_types", k, fallback);
};

/// AN ENGINE-GENERATED LINE in the locale: a string the overlay states whole is
/// taken whole, and only one it does not is rewritten phrase by phrase
/// (`effect_phrases`, an ordered [regex, replacement(, flags)] table, compiled
/// once per locale table).
const headlessPhraseMemo = new WeakMap();
function headlessTf(i18n, x) {
  if (!i18n || typeof x !== "string") return x;
  if (i18n.ui && i18n.ui[x]) return i18n.ui[x];
  let res = headlessPhraseMemo.get(i18n);
  if (!res) {
    res = (i18n.effect_phrases || []).flatMap(([pat, cn, flags]) => {
      try { return [[new RegExp(pat, flags || "gi"), cn]]; } catch (_) { return []; }
    });
    headlessPhraseMemo.set(i18n, res);
  }
  let s = x;
  for (const [re, cn] of res) s = s.replace(re, cn);
  return s;
}

/// A SPEAKER WITH NO PAGE: `meta` copied and named in `lang` from `i18n` (the
/// whole `/api/i18n` answer), English being the source and needing no table.
function headlessSpeaker(meta, i18n, lang, zone) {
  const table = lang && lang !== "en" ? (i18n || {})[lang] || null : null;
  const m = JSON.parse(JSON.stringify(meta));
  headlessApplyNames(m, table);
  return { meta: m, lang: lang || "en", t: (s) => (table && table.ui && table.ui[s]) || s,
    tf: (x) => headlessTf(table, x), dt: (ty) => headlessDT(table, ty), zone };
}

/// Translate a template and fill its `{named}` holes.
const headlessTrF = (say, template, params) => Object.entries(params || {}).reduce(
  (s, [k, v]) => s.split(`{${k}}`).join(v), say.t(template));
function headlessContributorText(say, person) {
  if (person?.official) return say.t("Official compute");
  if (!person?.name) return say.t("Anonymous contributor");
  const label = person.mark?.label;
  const shown = typeof label === "string" ? say.t(label) : label?.[say.lang] || label?.en;
  return person.name + (shown ? ` · ${shown}` : "");
}
function headlessWitnessesText(say, witnesses) {
  if (!Array.isArray(witnesses)) return say.t("Attribution is unavailable.");
  if (!witnesses.length) return say.t("Contributor not recorded");
  return witnesses.map((person, i) => `${say.t((person.role ? person.role === "verifier" : i > 0) ? "Verified by" : "Calculated by")}: ${headlessContributorText(say, person)}`).join(" · ");
}
function headlessWitnessesHtml(say, witnesses, origin) {
  if (!Array.isArray(witnesses) || !witnesses.length) return headlessEsc(headlessWitnessesText(say, witnesses));
  return witnesses.map((person, i) => {
    const text = headlessEsc(headlessContributorText(say, person));
    const who = person.name && /^[a-f0-9]{32}$/.test(person.profile || "")
      ? `<a class="user-link" href="${headlessEsc(origin)}/user/${person.profile}">${text}</a>` : text;
    return `${headlessEsc(say.t((person.role ? person.role === "verifier" : i > 0) ? "Verified by" : "Calculated by"))}: ${who}`;
  }).join(" · ");
}
function headlessNonaHelpRequest(meta) {
  const weapon = (meta.weapons || []).find(w => w.id === "torid") || (meta.weapons || []).find(w => w.riven_class === "rifle");
  return weapon ? {weapon:weapon.id,rank:meta.riven_rules?.max_rank ?? 8,
    bonuses:[{id:"critical_damage",roll:1},{id:"multishot",roll:1},{id:"weapon_recoil",roll:1}],
    malus:{id:"damage_to_corpus",roll:1}} : null;
}
function headlessBoardFile(meta, weapon, ruler) {
  const selected=(meta.benchmarks || []).find(b=>b.id===ruler);
  if (ruler && !selected) return null;
  return `/board/${selected?.cell_dir ? selected.cell_dir+"/" : ""}${encodeURIComponent(weapon)}.json`;
}
const publishedBoardRevisions = new WeakMap();
const publishedBoardRevisionOf = rows => publishedBoardRevisions.get(rows) || "";

/// Every reader pins the revision selected by the public catalog before it
/// reads a partition. An unavailable revision cannot be replaced by older rows.
function publishedBoardReader(read) {
  const deadline = (signal, ms) => {
    const timeout = typeof AbortSignal.timeout === "function" ? AbortSignal.timeout(ms) : (() => {
      const controller = new AbortController();
      setTimeout(() => controller.abort(), ms);
      return controller.signal;
    })();
    if (!signal) return timeout;
    if (AbortSignal.any) return AbortSignal.any([signal, timeout]);
    const controller = new AbortController();
    for (const source of [signal, timeout]) {
      if (source.aborted) controller.abort(source.reason);
      else source.addEventListener("abort", () => controller.abort(source.reason), { once: true, signal: controller.signal });
    }
    return controller.signal;
  };
  const fail = () => { throw new Error("The board could not be reached."); };
  const query = (path, params, signal, timeout = 8000) => read(path + "?" + new URLSearchParams(params), deadline(signal, timeout));

  async function catalog(scene, weapon, signal, ruler) {
    const entries = [];
    let limit;
    for (let after = ""; ;) {
      const params = { scene, after, ...(weapon ? { weapon } : {}), ...(ruler ? { ruler } : {}) };
      const ask = () => query("/api/board/pages/catalog", limit ? { ...params, limit } : params, signal, limit ? 15000 : 8000);
      let page;
      try {
        page = await ask();
      } catch (error) {
        if (signal?.aborted || limit || weapon || !ruler) throw error;
        // Resume at the same cursor with less data per response on a slow link.
        limit = 64;
        page = await ask();
      }
      if (!page?.ok || !Array.isArray(page.partitions)) fail();
      for (const entry of page.partitions) {
        const key = entry?.weapon + "/" + entry?.ruler;
        if (!entry || entry.scene !== scene || (weapon && entry.weapon !== weapon) || (ruler && entry.ruler !== ruler) ||
            typeof entry.weapon !== "string" || typeof entry.ruler !== "string" || key <= after ||
            !/^[a-f0-9]{64}$/.test(entry.revision) || !Number.isSafeInteger(entry.rows) || entry.rows < 0) fail();
        entries.push(entry);
        after = key;
      }
      if (page.next === null) return entries;
      if (!page.partitions.length || page.next !== after) fail();
    }
  }

  const waiting = [];
  let active = 0;
  const pump = () => {
    const job = waiting.shift();
    if (!job) return;
    active++;
    Promise.resolve().then(job.read).then(job.resolve, job.reject).finally(() => { active--; pump(); });
  };

  async function rows(entries, signal, firstPage) {
    const controller = new AbortController();
    const onAbort = () => controller.abort(signal.reason);
    if (signal?.aborted) controller.abort(signal.reason);
    else signal?.addEventListener("abort", onAbort, { once: true });
    const limited = read => new Promise((resolve, reject) => {
      if (controller.signal.aborted) { reject(controller.signal.reason); return; }
      waiting.push({ controller, read, resolve, reject });
      if (active < 4) pump();
    });
    controller.signal.addEventListener("abort", () => {
      for (let i = waiting.length - 1; i >= 0; i--) if (waiting[i].controller === controller)
        waiting.splice(i, 1)[0].reject(controller.signal.reason);
    }, { once: true });

    async function partition({ weapon, ruler, revision, rows: count }) {
      const at = (after, pages = 1) => limited(async () => {
        const params = { weapon, ruler, revision, after, ...(pages > 1 ? { pages } : {}) };
        let page;
        try {
          page = await query("/api/board/pages", params, controller.signal);
        } catch (error) {
          if (controller.signal.aborted) throw error;
          page = await query("/api/board/pages", { weapon, ruler, revision, after }, controller.signal, 15000);
        }
        if (!page?.ok || page.weapon !== weapon || page.ruler !== ruler || page.revision !== revision ||
            page.after !== after || page.count !== count || !Array.isArray(page.rows) ||
            page.rows.some(row => row.benchmark !== ruler)) fail();
        const end = after + page.rows.length;
        if (end > count || (end === count ? page.next !== null : !page.rows.length || page.next !== end)) fail();
        return page;
      });
      const first = await at(0);
      if (first.next === null) return first.rows;
      firstPage?.(weapon, ruler, first.rows);
      const step = first.rows.length, stride = step * 8;
      const result = new Array(count);
      function copy(page) {
        for (let i = 0; i < page.rows.length; i++) result[page.after + i] = page.rows[i];
      }
      copy(first);
      let next = first.next;
      await Promise.all(Array.from({ length: 4 }, async () => {
        while (next < count) {
          const begin = next, end = Math.min(begin + stride, count);
          next = end;
          for (let after = begin; after < end;) {
            const n = Math.ceil((end - after) / step);
            const page = await at(after, n);
            // Older readers serve one slice per request.
            if (page.rows.length !== end - after && page.rows.length !== step) fail();
            copy(page);
            after += page.rows.length;
          }
        }
      }));
      return result;
    }
    let failed = false;
    try {
      const result = (await Promise.all(entries.map(partition))).flat();
      publishedBoardRevisions.set(result, entries.map(entry => entry.revision).join(","));
      return result;
    } catch (error) {
      failed = true;
      throw error;
    } finally {
      signal?.removeEventListener("abort", onAbort);
      if (failed && !controller.signal.aborted) controller.abort();
    }
  }

  async function weapon(meta, id, ruler, signal) {
    const selected = (meta.benchmarks || []).find(b => b.id === ruler);
    if (ruler && !selected) return null;
    const entries = await catalog(selected?.cell_dir || "", id, signal);
    const partitions = ruler ? entries.filter(entry => entry.ruler === ruler) : entries;
    return rows(partitions, signal);
  }

  return { catalog, rows, weapon };
}

function headlessNonaHelp(say, riven, topic = "commands") {
  const t=say.t, all=say.meta.benchmarks || [], primary=all.find(b=>b.primary) || all[0];
  const request=headlessNonaHelpRequest(say.meta), weapon=say.meta.weapons?.find(w=>w.id===request?.weapon), name=weapon?.name || "weapon";
  const full=b=>headlessBenchmarkName(say.meta,b.id,t), short=b=>t(b.name.split(" · ")[0]);
  const groups=all.filter(b=>!b.base || b.base===b.id).map(base=>({id:base.id,name:short(base),
    rows:all.filter(b=>(b.base || b.id)===base.id).map(b=>({id:b.id,name:full(b),primary:!!b.primary}))}));
  const complex=all.find(b=>b.base==="standard_multi_target" && b.cell?.scene==="archimedea500" && b.cell?.shooting==="aimed_body")
    || all.find(b=>b.cell?.scene && b.cell?.shooting) || primary;
  const other=all.find(b=>b.id==="demolisher") || primary;
  const words = say.lang === "zh" || say.lang === "cn" ? {positive:"双暴 多重",any:"负任意",negative:"负弹匣",riven:"裂罅"} :
    {positive:"critical chance critical damage multishot",any:"any negative",negative:"-magazine capacity",riven:"riven"};
  const fx=riven?.ok && !riven.illegal?.length && riven.stats?.length === 4
    ? `fx ${name} ${complex?.id || ""} ${riven.stats.map(stat=>say.tf(stat.text)).join(" ")}` : "";
  const entries=[
    {command:"zk",title:t("Find a riven ranking"),syntax:t("zk weapon [ruler] [bonus stats] [malus] [count]"),
      note:t("Combine three bonus stats, a malus condition and a result count. A named malus is stricter than any malus."),
      examples:[`zk ${name} ${complex?.id || ""} ${words.positive} ${words.any} 10`,
        `zk ${name} ${other ? short(other) : ""} ${words.positive} ${words.negative} 10`]},
    {command:"pz",title:t("Find a measured build"),syntax:t("pz weapon [ruler] [riven] [count]"),
      note:t("Add riven to request builds with one; omit it to request riven-free builds."),
      examples:[`pz ${name} ${complex?.id || ""} ${words.riven} 10`,`pz ${name} ${other ? short(other) : ""} 10`]},
    {command:"fx",title:t("Calculate your own riven"),syntax:t("fx weapon [ruler] each stat with its card value"),
      note:t("Use max-rank card values: two or three bonuses and at most one malus. Keep printed signs and faction multipliers; negative recoil can be a bonus."),
      examples:fx ? [fx] : [], unavailable:fx ? "" : t("Use the values printed on your own card.")},
    {command:"gx",title:t("Find compute contributions"),syntax:t("gx [count or public nickname]"),
      note:t("Use a count for the ranking, or a contributor's exact public nickname for their record."),examples:["gx 10"]},
  ];
  return {lang:say.lang,topic:topic==="rulers"?"rulers":"commands",title:t(topic==="rulers"?"Choose a board (ruler)":"Nona · Command guide"),
    intro:t("Choose what to do, select a ruler, then add your conditions."),groups,entries,
    default:t("Without a ruler, the command uses {ruler}.").replace("{ruler}",primary ? full(primary) : "—"),
    rulerNote:t("Short names select default conditions. A full ruler ID selects enemy strength and shooting conditions."),
    complex:complex ? {id:complex.id,name:full(complex)} : null,
    optional:t("Square brackets are optional; do not type the brackets. Counts are 1–10 for zk, pz and gx."),
    next:t("Send help rulers for the complete board IDs and conditions."),
    results:t("Riven gain compares with the best riven-free build under the same ruler. FX delivers after replay; independent agreement still controls contribution credit."),
    credit:t("Board entries retain calculation and verification attribution. An FX result names its delivery author. Account identity settings control public names and labels.")};
}
function headlessNonaHelpText(guide, origin, caption = false) {
  const link=origin+"/nona/help/card"+(guide.topic==="rulers"?"?topic=rulers":"");
  if (guide.topic === "rulers" && !caption) return [guide.title,guide.default,guide.rulerNote,
    ...guide.groups.flatMap(group=>[group.name,...group.rows.map(row=>row.id)]),link].join("\n");
  if (caption) return [guide.title,guide.rulerNote,...guide.entries.slice(0,3).map(entry=>entry.examples[0]).filter(Boolean),guide.next,link].join("\n");
  return [guide.title,guide.intro,guide.default,guide.rulerNote,...guide.groups.map(group=>`${group.name}: ${group.id}`),
    guide.complex ? guide.complex.name+"\n"+guide.complex.id : "",
    ...guide.entries.flatMap(entry=>[entry.title,entry.syntax,entry.note,...entry.examples,entry.unavailable || ""]),
    guide.optional,guide.results,guide.credit,guide.next,link].filter(Boolean).join("\n");
}
function headlessNonaHelpCard(guide, origin) {
  const esc=headlessEsc, rulers=guide.topic==="rulers";
  const examples=entry=>entry.examples.map(command=>`<pre class="nh-command"><code>${esc(command)}</code></pre>`).join("");
  const group=part=>headlessCardBox(`<b>${esc(part.name)}</b>`,part.rows.map(row=>
    `<div class="nh-ruler-row"><code>${esc(row.id)}</code><span>${esc(row.name)}</span></div>`).join(""));
  return `<article class="nona-help"><header class="lc-top"><span class="brand">WF<span>Sim</span></span><span class="sb-empty">wfsim.app</span></header>
    <h1 class="lc-title">${esc(guide.title)}</h1><p class="nh-intro">${esc(guide.intro)}</p>
    ${headlessCardBox(`<b>ruler</b>`,`<p>${esc(guide.default)}</p><p>${esc(guide.rulerNote)}</p>
      <div class="nh-families">${guide.groups.map(part=>`<span><b>${esc(part.name)}</b><code>${esc(part.id)}</code></span>`).join("")}</div>
      ${guide.complex ? `<p class="nh-scope">${esc(guide.complex.name)}</p><pre class="nh-command"><code>${esc(guide.complex.id)}</code></pre>` : ""}`)}
    ${rulers ? `<div class="nh-ruler-grid">${guide.groups.map(group).join("")}</div>` : guide.entries.map(entry=>
      headlessCardBox(`<b class="nh-key">${esc(entry.command)}</b><b>${esc(entry.title)}</b>`,
        `<p class="nh-syntax">${esc(entry.syntax)}</p>${examples(entry)}<p>${esc(entry.note)}</p>${entry.unavailable ? `<p>${esc(entry.unavailable)}</p>` : ""}`)).join("")}
    <p class="nh-foot">${esc(guide.optional)}</p><p class="nh-foot">${esc(guide.results)}</p><p class="nh-foot">${esc(guide.credit)}</p>
    <footer class="lc-foot"><span>${esc(guide.next)}</span><span>${esc(origin.replace(/^https?:\/\//,""))}/nona/help/card</span></footer></article>`;
}
function headlessBoardRecord(weapon, row) {
  const riven = row.riven || (row.riven_pos?.length ? { bonuses: row.riven_pos, malus: row.riven_neg, rolls: row.riven_rolls } : null);
  return { weapon, mods: row.mods || [], evolutions: row.evolutions || [], arcanes: row.arcanes || [],
    valence: row.valence || "", exilus: row.exilus || "", grip: row.grip || "", loader: row.loader || "", link: row.link || "",
    ...(row.wielder ? { wielder: JSON.parse(JSON.stringify(row.wielder)) } : {}),
    ...(riven ? { riven_pos: riven.bonuses, riven_neg: riven.malus || "", riven_rolls: riven.rolls } : {}) };
}
async function headlessMeasurementWitnesses(weapon, rows, { api: request, names }) {
  const found = new Map(rows.map(row => [row, []]));
  const known = [...new Set(rows)].filter(row => row.measured_at && row.measured_by && row.benchmark && Number.isFinite(row.score));
  if (!known.length) return found;
  try {
    const keys = await request("/api/build/keys", { kind: "build", builds: known.map(row => headlessBoardRecord(weapon, row)) });
    if (!keys?.ok || keys.keys?.length !== known.length) throw new Error("identity unavailable");
    const records = known.map((row, i) => ({ identity: keys.keys[i], ruler: row.benchmark, mode: row.mode || "base",
      score: row.score, measured_at: row.measured_at, measured_by: row.measured_by }));
    const response = await names({ rows: records.filter(row => /^[a-f0-9]{32}$/.test(row.identity || "")) });
    if (!response?.ok || !Array.isArray(response.rows)) throw new Error("attribution unavailable");
    known.forEach((row, i) => {
      const ref = records[i], match = response.rows.find(item => item.identity === ref.identity && item.ruler === ref.ruler && item.mode === ref.mode
        && String(item.measured_at).slice(0,16) === String(ref.measured_at).slice(0,16));
      found.set(row, match?.witnesses || []);
    });
  } catch (_) { known.forEach(row => found.set(row, null)); }
  return found;
}

/// ANY VALUE, NEVER A THROW: null and undefined are drawn as nothing.
const headlessEsc = (s) => String(s ?? "").replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));

/// A PICTURE'S ADDRESS, same-origin: `.webp` is appended, not substituted, since
/// six names in the cache differ only by extension (`Sobek.png` the shotgun,
/// `Sobek.jpg` Shattering Justice).
const headlessImg = (name) => {
  if (!name) return null;
  const s = String(name);
  return "/img/" + encodeURIComponent((s.startsWith("wiki:") ? s.slice(5) : s) + ".webp");
};
/// A picture in a list: lazy, since a list draws hundreds, and hidden when it fails.
const headlessImgTag = (src, cls) => src ? `<img class="${cls || ""}" src="${src}" loading="lazy" onerror="this.style.visibility='hidden'"/>` : `<span class="${cls || ""}"></span>`;

/// WHAT A SCENARIO IS JUDGED BY, from the table `meta` publishes, never asked
/// as "is it dps": an unknown id is the default, and `fallback` is the one
/// named before any table has arrived.
const headlessMetricOf = (meta, id, fallback = null) => {
  const all = meta.metrics || [];
  return all.find((m) => m.id === (id || meta.metric_default))
    || all.find((m) => m.id === meta.metric_default)
    || fallback;
};

/// Kill score PER MINUTE. The score is whole kills plus the fraction of the
/// current target's pool already drained, so it grows with the engagement —
/// dividing by the clock is what makes two runs of different length
/// comparable, exactly as DPS does for damage.
/// A MISSING score or clock is NaN, never 0: an unknown drawn as "0 KPM" reads as
/// a build that killed nothing (a search row once read for a field it lacks).
const headlessKpm = (score, duration) => (score == null || !(Number(duration) >= 0) ? NaN
  : duration > 0 ? (Number(score) * 60) / duration : 0);

/// A RUN'S NUMBER IN METRIC `m`. `score` off the wire is kill PROGRESS over the
/// whole engagement, so a per-minute metric turns it into a rate; a metric that
/// is already a rate reads its own field and is left alone. A result without
/// that field is NaN, which every formatter draws as "—".
const headlessMetricValue = (m, r) => {
  const raw = (r || {})[m.field];
  if (raw == null) return NaN;
  return m.per_minute ? headlessKpm(raw, (r || {}).duration) : Number(raw);
};

/// A NUMBER NOT KNOWN is "—", never a zero that looks measured.
const HEADLESS_UNKNOWN = "—";
/// A SCORE, SPELLED THE WAY THE BOARD SPELLS IT (`data::boards::format_score`):
/// four significant figures with four decimals as the floor.
const headlessFmtScore = (x) => {
  const v = Number(x);
  if (x == null || !Number.isFinite(v)) return HEADLESS_UNKNOWN;
  if (v === 0) return (0).toFixed(4);
  const mag = Math.floor(Math.log10(Math.abs(v)));
  return v.toFixed(Math.min(12, Math.max(4, 3 - mag)));
};

const headlessPrettify = (id) => id.replace(/_/g, " ").replace(/\b\w/g, (c) => c.toUpperCase());

// ---- a mode's name -------------------------------------------------------------

const HEADLESS_TRIGGER_WORD = {
  auto: "fully automatic", semi_auto: "semi-auto", burst: "burst",
  charge: "charged", held: "held", projectile: "projectile",
};

/// A FORM, NAMED WITH WHAT TELLS IT FROM THE FORM BESIDE IT: its trigger, or
/// its draw. A form named after its trigger does not say it twice — compared on
/// the source strings, both checked non-empty, since a Chinese string strips to
/// "" and `"".includes("")` is true.
function headlessFiredForm(say, f) {
  const word = f && HEADLESS_TRIGGER_WORD[f.trigger];
  const nm = say.t((f || {}).name || "");
  if (!word) return nm;
  if (f.charge_seconds) {
    return headlessTrF(say, "{form} ({secs}s charge)", { form: nm, secs: (+f.charge_seconds).toFixed(2) });
  }
  const flat = (x) => String(x || "").toLowerCase().replace(/[^a-z]/g, "");
  const said = (a, b) => !!flat(a) && !!flat(b) && flat(a).includes(flat(b));
  const how = say.t(word);
  return said(f.name, word) || said(nm, how) ? nm : headlessTrF(say, "{form} ({how})", { form: nm, how });
}

/// Is this mode a CYCLE — one form filling a gauge the other spends?
const headlessIsCycleMode = (id) => id === "cycle" || String(id).endsWith("_cycle");

/// THE FORM A CYCLE SPENDS — the gauge-fed one.
const headlessEarnedForm = (w) =>
  ((w || {}).forms || []).find((x) => !x.is_default && x.gauge_switched) || null;

/// THE FORM A MODE IS ABOUT: the one it fires, and for a cycle the one it fills
/// the gauge in — `<mode>_cycle`, the bare `cycle` being the arsenal's own.
function headlessModeForm(w, id) {
  const forms = (w || {}).forms || [];
  const def = forms.find((x) => x.is_default) || forms[0] || null;
  const declared = ((w || {}).declared_modes || {})[id];
  if (declared) return forms.find((x) => x.id === declared.form) || def;
  // A DETONATED THROW FIRES THE THROW.
  const fed = id === "cycle" ? "base" : String(id).replace(/_cycle$/, "").replace(/_detonate$/, "");
  if (fed === "base") return def;
  if (fed === "transformed") return headlessEarnedForm(w);
  // MORE THAN ONE ALTERNATE — a tapped shot AND an Incarnon form — told apart by the gauge.
  if (fed === "alternate") return forms.find((x) => !x.is_default && !x.gauge_switched) || null;
  // A MODE ID THAT IS A FORM ID, LAST: the form KIND `base` is a bow's tapped
  // shot while the `base` MODE is the drawn one.
  return forms.find((x) => x.id === fed) || def;
}

/// A MODE'S NAME, which is its FORM's: a declared mode carries its own, a cycle
/// is named after the form it spends, and a stance never renames a mode.
function headlessBareModeLabel(say, w, id) {
  const declared = ((w || {}).declared_modes || {})[id];
  if (declared) return say.t(declared.name);
  if (headlessIsCycleMode(id)) {
    const f = headlessEarnedForm(w);
    return f ? headlessTrF(say, "{form} cycle", { form: say.t(f.name) }) : say.t("cycle");
  }
  const f = headlessModeForm(w, id);
  if (f && /_detonate$/.test(id)) return headlessTrF(say, "{form}, detonated", { form: say.t(f.name) });
  return f ? say.t(f.name) : say.t(id);
}

/// …TOLD FROM A SIBLING THAT READS THE SAME: a cycle by the form that fills its
/// gauge, anything else by how it is fired.
function headlessModeLabel(say, w, id) {
  const name = headlessBareModeLabel(say, w, id);
  const twin = ((w || {}).modes || []).some((o) => o !== id && headlessBareModeLabel(say, w, o) === name);
  const f = twin && headlessModeForm(w, id);
  if (!f) return name;
  return headlessIsCycleMode(id)
    ? headlessTrF(say, "{form} cycle ({base})", { form: say.t((headlessEarnedForm(w) || {}).name || ""), base: say.t(f.name) })
    : headlessFiredForm(say, f);
}

// ---- a board row as a build ------------------------------------------------------

/// A BOARD RIVEN'S LOCAL NAME, derived from its shape AND each roll, so one row
/// opened twice is one riven and two rows at two corners are two.
function headlessBoardRivenName(say, rv) {
  const stat = (id, i) => {
    const roll = (rv.rolls || [])[i];
    return roll == null ? id : `${id} x${roll}`;
  };
  const bonuses = rv.bonuses || [];
  return `${say.t("board")} · ${bonuses.map(stat).join(" / ")}`
    + (rv.malus ? ` − ${stat(rv.malus, bonuses.length)}` : "");
}
/// One board riven as a riven PRESET's state — the editor's own shape.
const headlessBoardRivenState = (rv) => ({
  bonuses: (rv.bonuses || []).map((id, i) => ({ id, roll: (rv.rolls || [])[i] ?? 1 })),
  malus: rv.malus
    ? { id: rv.malus, roll: (rv.rolls || [])[(rv.bonuses || []).length] ?? 1 }
    : null,
  rank: 8,
  polarity: "madurai",
});

/// A BOARD ROW AS A BUILD STATE's axes, its riven named \`riven:<board name>\` and
/// registered in `defs` (by that id) rather than written anywhere.
///
/// A row carries its mains in `mods` with a melee's stance appended, told apart
/// by being one, and its exilus as a field of its own; a row written before the
/// slot was recorded packed nine, the ninth the exilus by position. A row has
/// no wielder (every ruler scores in the Prototype's hands), and its valence is
/// at the roll's maximum, the ruler's own term.
function headlessBoardRowAxes(say, w, row, defs) {
  const card = headlessModOf(say.meta);
  const ids = (row.mods || []).slice();
  const si = ids.findIndex((id) => (card(headlessSplitRank(id)[0]) || {}).stance);
  const stance = si >= 0 ? ids.splice(si, 1)[0] : null;
  const ex = row.exilus && row.exilus !== "none" ? row.exilus : null;
  const main = ids.filter((id) => id !== ex);
  const out = Array.from({ length: 10 }, () => ({ mod: null, pol: null, rank: null }));
  main.slice(0, 8).forEach((id, i) => { out[i].mod = id; });
  out[HEADLESS_EXILUS].mod = ex || main[8] || null;
  if (stance) out[HEADLESS_STANCE].mod = stance;
  return {
    mode: row.mode || "base",
    wielder: null,
    slots: out.map((s) => {
      const id = s.mod;
      if (id !== BOARD_RIVEN_SLOT || !row.riven) {
        const [c, rank] = headlessSplitRank(id);
        return { mod: c, pol: null, rank };
      }
      const local = "riven:" + headlessBoardRivenName(say, row.riven);
      defs[local] = row.riven;
      return { mod: local, pol: null, rank: null };
    }),
    evoSel: (row.evolutions || []).reduce((m, id, k) => ({ ...m, [k + 1]: id }), {}),
    arcane: (row.arcanes || []).length ? row.arcanes : ["none"],
    arcaneRank: [null],
    valence: row.valence ? { element: row.valence, bonus: (w.valence || {}).max || 0 } : null,
    assembly: row.grip ? { grip: row.grip, ...(row.link ? { link: row.link } : { loader: row.loader }) } : null,
  };
}

// ---- a build as a card -------------------------------------------------------------

/// A MODULAR WEAPON'S TWO PARTS AS CHIPS, named from its own assembly spec.
function headlessPartChips(w, grip, component) {
  const s = (w || {}).assembly || {};
  const name = (list, id) => ((list || []).find((x) => x.id === id) || {}).name || headlessPrettify(id);
  return [grip && { label: name(s.grips, grip), key: "part:" + grip },
    component && { label: name(s[(s.component || "loader") + "s"], component), key: "part:" + component }].filter(Boolean);
}

/// A WEAPON'S EVOLUTIONS AS CHIPS, tier first, by id.
function headlessEvoChips(w, ids) {
  return ((w || {}).evolutions || []).map((t) => {
    const o = t.options.find((x) => ids.includes(x.id));
    return o ? { img: o.icon ? headlessImg(o.icon) : null, label: `${t.tier} · ${o.name}`, key: "evo:" + o.id } : null;
  }).filter(Boolean);
}

/// Slot positions, not mod eligibility, decide which row a card belongs to.
function headlessWeaponModSections(meta, w, slots, chip) {
  const card = headlessModOf(meta);
  const pool = (w.mods || []).map(card).filter(Boolean);
  const at = (i) => [chip(slots[i], i)].filter(Boolean);
  return {
    stance: pool.some((m) => m.stance) ? at(HEADLESS_STANCE) : null,
    mods: slots.slice(0, 8).map(chip).filter(Boolean),
    exilus: w.has_exilus_slot !== false && pool.some((m) => m.exilus) ? at(HEADLESS_EXILUS) : null,
  };
}

/// A BUILD AS CHIPS — the one brief every surface that shows a build draws. It
/// takes a DESCRIPTOR, never live state; a section given as null is not drawn,
/// an empty one says so. Aura or stance, main mods and exilus have their own
/// rows in Builder order. Valence keeps its element and percentage together.
function headlessBuildCardHtml(say, d) {
  const esc = headlessEsc;
  const chip = (c) => `<span class="sb-chip${c.cls ? " " + c.cls : ""}"${c.title ? ` title="${esc(c.title)}"` : ""}>` +
    `${c.img ? headlessImgTag(c.img, "sb-img") : ""}<span>${esc(c.label)}</span>${c.rank != null ? `<span class="rk">R${c.rank}</span>` : ""}</span>`;
  const section = (head, chips, empty) => chips == null ? ""
    : `<div class="sb-h">${head}</div><div class="sb-chips">${chips.map(chip).join("") || `<span class="sb-empty">${empty}</span>`}</div>`;
  return [
    d.mode != null ? section(say.t("Mode"), [{ label: d.mode, cls: d.modeCls }]) : "",
    section(say.t("Aura"), d.aura, say.t("no aura")),
    section(say.t("Stance"), d.stance, say.t("empty slot")),
    section(`${say.t("Mods")} · ${d.mods.length}`, d.mods, say.t("no mods equipped")),
    section(say.t("Exilus"), d.exilus, say.t("empty slot")),
    d.riven || "",
    d.parts ? section(say.t("Parts"), d.parts) : "",
    section(say.t("Arcane"), d.arcanes, say.t("no arcane")),
    section(say.t("Evolutions"), d.evolutions, say.t("none selected")),
    d.valence ? section(say.t("Valence"), [{ label: d.valence, cls: d.valenceCls }]) : "",
    d.emissive ? section(say.t("Emissive element"), [{ label: d.emissive, cls: d.emissiveCls }]) : "",
  ].join("");
}

const headlessRivenCardHead = (say) => `<div class="sb-h">${headlessEsc(say.t("Riven"))}</div>`;
/// RED IS THE MALUS, by its slot: a sign says nothing on recoil, whose bonus is a minus.
const headlessRivenCardChips = (stats) => stats.map((x) => `<span class="sb-chip${x.malus ? " neg" : ""}"><span>${
  headlessEsc(x.label)}</span>${x.roll != null ? `<span class="rk">×${Number(Number(x.roll).toFixed(3))}</span>` : ""}</span>`).join("");
const headlessRivenCardBody = (say, got) => headlessRivenCardHead(say)
  + `<div class="sb-chips">${headlessRivenCardChips(got.stats)}</div>`;
/// A RIVEN AS `/api/riven` PRINTED IT: the name the game gives it and each stat
/// line in the locale — the page never computes a riven value itself.
function headlessRivenTitle(meta, answer) {
  if (!answer.name_root) return answer.name || "";
  const base = (meta.weapons || []).find(w => w.riven_family === answer.name_family
    && (w.name_en || w.name) === answer.name_family);
  return (base?.name || answer.name_family) + " " + answer.name_root;
}
const headlessRivenAnswer = (say, a) => ({ generated: headlessRivenTitle(say.meta, a),
  stats: rivenDisplayOrder((say.meta.riven_stats || {})[a.class] || [], a.stats || [])
    .map((x) => ({ label: say.tf(x.text), roll: x.roll, malus: x.slot === "malus" })) });
/// THE RIVEN SECTION OF A BUILD CARD for `r` (`{ name, spec }`), its stats `got`
/// (`headlessRivenAnswer`'s shape), keyed so a later answer can fill it in place.
const headlessRivenSection = (say, w, r, got) => !r ? ""
  : `<div data-riven-card="${headlessEsc(JSON.stringify([w.id, r.spec]))}">${
    headlessRivenCardBody(say, got)}</div>`;

/// A BUILD STATE AS THE SIMULATOR'S CARD, drawn with ITS weapon's mods. `riven`
/// answers a riven id with `{ name, section }` — its name and its drawn section,
/// which only the caller can know; `pinned(key)` marks a position a start pins.
function headlessCardOfState(say, st, w, riven, pinned = () => "") {
  const card = headlessModOf(say.meta);
  const has = new Set(w.mods || []);
  const arcs = st.arcane || [];
  const ranks = st.arcaneRank || [];
  const rivenId = ((st.slots || []).find((s) => s && String(s.mod || "").startsWith("riven:")) || {}).mod;
  return headlessBuildCardHtml(say, {
    mode: headlessModeLabel(say, w, st.mode),
    modeCls: pinned("mode:0"),
    valenceCls: pinned("valence:0"),
    emissiveCls: pinned("emissive_element:0"),
    ...headlessWeaponModSections(say.meta, w, st.slots || [], (s, i) => {
      if (s && String(s.mod || "").startsWith("riven:")) return { label: riven(s.mod).name || say.t("Riven"), cls: pinned("mods:" + i) };
      const m = s && s.mod && has.has(s.mod) && card(s.mod);
      return m ? { img: headlessImg(m.image), label: m.name, rank: s.rank == null ? m.max_rank : s.rank,
        cls: pinned("mods:" + i) } : null;
    }),
    riven: rivenId ? riven(rivenId).section : "",
    arcanes: (w.arcane_slots || 0) >= 1
      ? arcs.map((id, i) => {
        const a = id !== "none" && (say.meta.arcanes || []).find((x) => x.id === id);
        return a ? { img: headlessImg(a.image), label: a.name, rank: ranks[i] ?? ((a.ranks || []).length - 1),
          cls: pinned("arcane:" + i) } : null;
      }).filter(Boolean)
      : null,
    parts: st.assembly ? headlessPartChips(w, st.assembly.grip, st.assembly.link || st.assembly.loader).map((p, i) => ({ ...p, cls: pinned("assembly:" + i) })) : null,
    evolutions: w.uses_evo2 ? headlessEvoChips(w, Object.values(st.evoSel || {}).filter(Boolean)).map((e) => ({ ...e, cls: pinned("evo:0") })) : null,
    valence: w.valence && st.valence
      ? `${say.dt(st.valence.element)} +${Math.round(st.valence.bonus * 1000) / 10}%` : null,
    emissive: w.emissive_option && (st.emissive_element || st.wielder?.options?.emissive_element)
      ? say.dt(st.emissive_element || st.wielder?.options?.emissive_element) : null,
  });
}

const headlessRulerUnit = (name) => {
  const last = String(name || "").split(" · ").pop();
  return last && last.length <= 6 ? last : "";
};

/// Every summary claim is derived from published rows under one ruler.
function headlessLibraryFacts(meta, w, rows, benchmark, mode) {
  const scoped = rows.filter((r) => r.benchmark === benchmark && (!mode || r.mode === mode))
    .slice().sort((a, b) => b.score - a.score);
  const known = new Set(rows.map((r) => r.benchmark));
  return { top: scoped[0], free: scoped.find((r) => !r.riven), riven: scoped.find((r) => r.riven),
    count: scoped.length, modes: new Set(scoped.map((r) => r.mode)).size,
    measured: (meta.benchmarks || []).filter((b) => known.has(b.id)).length,
    total: (meta.benchmarks || []).length, updated: boardMeasuredAt(scoped) };
}
function headlessLibrarySummary(say, w, rows, benchmark, mode = null, label = null) {
  const facts = headlessLibraryFacts(say.meta, w, rows, benchmark, mode);
  const bench = (say.meta.benchmarks || []).find((b) => b.id === benchmark);
  const esc = headlessEsc, t = say.t;
  const unit = headlessRulerUnit(t(bench?.name || ""));
  const shown = (r) => String(r.shown ?? r.score.toFixed(2)) + (unit ? " " + unit : "");
  const link = (r, text, kind) => `<a href="${headlessWeaponPath(say.meta.weapons, w.id)}/builder?bench=${encodeURIComponent(benchmark)}&amp;mode=${encodeURIComponent(r.mode)}&amp;riven=${r.riven ? 1 : 0}" data-library-build="${kind}">${esc(text)}</a>`;
  const fill = (s, values) => {
    let out = esc(t(s));
    for (const [key, value] of Object.entries(values)) out = out.replace("{" + key + "}", value);
    return out;
  };
  const top = facts.top;
  const lead = top ? fill("Among published builds under these conditions, {build} has the highest result: {score}.", {
    build: link(top, headlessTrF(say, top.riven ? "the {mode} build with a riven" : "the {mode} build without a riven",
      { mode: headlessModeLabel(say, w, top.mode) }), "top"), score: `<strong>${esc(shown(top))}</strong>`,
  }) : esc(t("No build has been measured under these board conditions."));
  let comparison = "";
  if (facts.free && facts.riven) {
    comparison = fill("The best published riven build reaches {riven}; the best riven-free build reaches {plain}.", {
      riven: link(facts.riven, shown(facts.riven), "riven"), plain: link(facts.free, shown(facts.free), "free"),
    });
    if (facts.free.score > 0) {
      const gap = facts.riven.score / facts.free.score - 1;
      comparison += " " + esc(gap === 0 ? t("Their published results are equal.") : headlessTrF(say,
        gap > 0 ? "The riven build is {gap}% higher." : "The riven build is {gap}% lower.", { gap: Math.abs(gap * 100).toFixed(1) }));
    }
  } else if (top) comparison = esc(t(facts.riven ? "No riven-free build has been published under these conditions yet."
    : "No riven build has been published under these conditions yet."));
  const gaps = ((w.unmodeled_parts || []).length ? w.unmodeled_parts : w.unmodeled || []).map((g) => headlessGap(g, t)).filter(Boolean);
  return `<section class="fold sect library-summary shut" data-fold="library-summary"><h2 class="fold-h">${esc(t("Summary"))}`
    + (top ? ` <span class="sim-hint">${esc(shown(top))}</span>` : "") + `</h2><div class="library-summary-body">`
    + `<p class="library-summary-scope">${esc(label || t(bench?.name || benchmark))}${mode ? " · " + esc(headlessModeLabel(say, w, mode)) : ""}</p>`
    + `<p data-library-lead>${lead}</p>` + (comparison ? `<p data-library-comparison>${comparison}</p>` : "")
    + `<p class="library-summary-coverage">${esc(headlessTrF(say, "This scope contains {builds} build records across {modes} ways of using the weapon.", { builds: facts.count, modes: facts.modes }))} `
    + `${esc(headlessTrF(say, "Published results cover {measured} of {total} board conditions for this weapon.", { measured: facts.measured, total: facts.total }))}</p>`
    + (gaps.length ? `<details class="support-details"><summary>${esc(t("Not modelled here"))}</summary><ul>${gaps.map((g) => `<li>${esc(g)}</li>`).join("")}</ul></details>` : "")
    + (facts.updated ? `<span class="fd-when">${esc(headlessTrF(say, "updated {t}", { t: measuredText(facts.updated, say.zone) }))}</span>` : "") + `</div></section>`;
}

// ---- the long image ------------------------------------------------------------------
//
// docs/AGENT.md §"The QQ bot". A weapon's answer laid out to be sent as one
// picture, from the page's own components — the simulator's build card and the
// board's published numbers — so a chat image and the site are one design. The
// page's `/weapons/<Name>/card` draws it with this, and so does the bot with no
// page; only what each must FETCH differs (`headlessLongCard`'s `got`).

const HEADLESS_CARD_MAX = 10;
/// A BUILD'S OWN RECORD: when it was measured and by which engine of WFSim
/// (`measured_by`, the engine id — the one version every row states). Each
/// build carries its own: a rescore replaces them one by one.
function headlessMeasuredRecord(say, row, words = true) {
  const r = row || {};
  const at = r.measured_at ? measuredText(r.measured_at, say.zone) : "";
  return [
    at ? headlessEsc(words ? headlessTrF(say, "measured {t}", { t: at }) : at) : "",
    r.measured_by ? `${words ? headlessEsc(say.t("engine")) + " " : ""}${headlessEsc(r.measured_by)}` : "",
  ].filter(Boolean).join(" · ") + (say.computationRecord ? say.computationRecord(r) : "");
}

/// WHAT A CARD ADDRESS ASKS FOR, clamped to what a card shows.
function headlessCardAsk(search) {
  const p = new URLSearchParams(search);
  const n = Math.max(1, Math.min(HEADLESS_CARD_MAX, Math.round(Number(p.get("n"))) || 3));
  const kind = ["zk", "appraise"].includes(p.get("kind")) ? p.get("kind") : "pz";
  return { kind, ruler: p.get("ruler") || "", n, code: (p.get("code") || "").toUpperCase(), result: Number(p.get("result")) || 0,
    riven: { bonuses: (p.get("has") || "").split(",").filter(Boolean), malus: p.get("malus") || null },
    withRiven: p.get("rv") === "1" };
}

/// THE GRADE, 0 to 100 and linear in the gain: 100 × (card − the riven-free
/// leader) ÷ (the board's #1 − that leader), rounded down. At or past #1 is 100,
/// so the first riven measured where the board has none is 100 too; no better
/// than going without one is 0. `best` is the #1 the grade was read against.
function headlessRivenGrade(score, free, riven) {
  const best = Math.max(free, riven);
  const grade = score >= best ? 100 : score <= free ? 0 : Math.floor(100 * (score - free) / (best - free));
  return { grade, best: headlessFmtScore(best), best_riven: riven > free };
}

/// WHAT THE GRADE STOOD ON, every term of it: the formula, the two numbers it
/// divides, how many rivens the board had, when, and what is approximate.
function headlessRivenGradeNotes(say, v) {
  const locale = say.lang === "zh" || say.lang === "cn" ? "zh-CN" : "en-US";
  const when = (t) => {
    const zone = new Intl.DateTimeFormat(locale, { timeZoneName: "short", timeZone: say.zone }).formatToParts(new Date(t)).find((x) => x.type === "timeZoneName");
    return `${measuredText(t, say.zone)}${zone ? ` (${zone.value})` : ""}`;
  };
  return [
    say.t("Grade = 100 × (this card − the best build without a riven) ÷ (the board's #1 − the best build without a riven), linear and rounded down; at or past the #1 is 100, no better than going without a riven is 0."),
    !v.of ? say.t("The board has measured no riven of this weapon under this ruler: this card is the first, so it is 100.")
      : headlessTrF(say, "Read against: the board's #1 {best} ({which}), the best build without a riven {free}, and the {n} rivens the board has measured under this ruler, each at its god roll (every positive stat at its ceiling, the negative at its floor).",
        { best: v.best, which: v.best_riven ? say.t("with a riven") : say.t("without a riven"), free: v.top == null ? "—" : v.top, n: v.of }),
    v.board_at ? headlessTrF(say, "The board as last measured {t}; graded {g}.", { t: when(v.board_at), g: when(v.at) }) : headlessTrF(say, "Graded {g}.", { g: when(v.at) }),
    headlessTrF(say, "Approximate: this card's build is a quick search ({k} starts, {c} fights a candidate, one build kept), not proven its best, so the grade is a floor. Its number is the official fight, {runs} fights, at the card's own rolls, the same fight the board's rows are measured in.",
      { k: v.starts, c: v.candidate_runs, runs: v.runs }),
  ];
}

const headlessCardShown = (r) => String(r.shown != null ? r.shown : (r.score || 0).toFixed(4));
const headlessCardBox = (head, body) => `<section class="lc-box"><div class="lc-head">${head}</div>${body}</section>`;

/// THE REPLAY of an appraisal's answer `job` (`/api/appraise/<code>?result=`) on
/// weapon `w`: the board's own door judges the build, then the official fight
/// runs it at the ruler's runs with the asker's card at its real rolls and rank,
/// scored in the ruler's metric. Against the board's `rows` of the weapon: its
/// riven-free leader for this ruler, and where the card would stand among the
/// rivens it has measured. `host.check(build)` answers `/api/board/check` and
/// `host.simulate(body)` `/api/simulate` — the page spreads a simulation over
/// its fleet and the bot runs it on its own engine, the same answer either way;
/// `host.now()`, when given, is the clock the verdict is dated by.
async function headlessAppraisalReplay(say, w, job, rows, host) {
  const meta = say.meta;
  const build = job.result.build || {};
  const check = await host.check(build).catch(() => null);
  if (!check || check.ok === false || check.accepted === false) {
    return { ok: false, reason: (check && check.reason) || say.t("the board could not judge this build") };
  }
  const bench = (meta.benchmarks || []).find((b) => b.id === job.ruler);
  const met = bench && headlessMetricOf(meta, (bench.scenario || {}).metric);
  if (!met) return { ok: false, reason: say.t("the board could not judge this build") };
  // THE ASKER'S CARD as a riven of its own, nameless so it reads "Riven" as a
  // board row's does.
  const rv = job.riven || {};
  const id = headlessNewRivenId();
  const riven = { ...headlessWithDrafts(meta, { bonuses: rv.bonuses || [], malus: rv.malus || null,
    rank: rv.rank != null ? rv.rank : (meta.riven_rules || {}).max_rank, polarity: rv.polarity || "madurai" }), __weapon: w.id };
  const mod = "riven:" + id;
  const state = { weapon: w.id, ...headlessBoardRowAxes(say, w,
    { ...build, mods: (build.mods || []).map((m) => (m === BOARD_RIVEN_SLOT ? mod : m)) }, {}) };
  // THE RULER'S OWN FIGHT AND RUNS, not a reader's: the grade divides this
  // number by the board's, and a board row is fought at the ruler's runs.
  const contact = 2 * (Number(meta.body_radius_m) || 0.25);
  const scenario = headlessRulerScenario(meta, bench.scenario, w.id);
  const sim = { ...headlessScenarioOnto(meta, scenario, contact, met.id), __weapon: w.id };
  const runs = scenario.runs;
  const r = await host.simulate({ ...headlessSeat(meta, state, undefined), rivens: [{ id, name: "", spec: riven }],
    ...sim, runs, custom_enemies: [], buffs: sim.buffs || {}, also_acting: [] });
  if (!r || r.ok === false) return { ok: false, reason: (r && r.error) || say.t("the replay did not run") };
  const score = headlessMetricValue(met, r);
  if (host.board) rows = await host.board(w.id, job.ruler);
  if (!Array.isArray(rows)) return { ok: false, reason: say.t("the board could not be reached") };
  const mine = rows.filter((x) => x.benchmark === job.ruler);
  const free = pooledRanking(rankBoard(mine.filter((x) => !x.riven), [job.ruler], w.modes))[0];
  const rivens = pooledRivens(meta, w, mine, job.ruler).rivens;
  const preset = ((meta.search_presets || {}).presets || []).find((p) => p.riven) || {};
  return { ok: true, score, shown: headlessFmtScore(score), state, riven, metric: met.id, reference_rows: mine,
    top: free ? headlessCardShown(free.row) : null, gain: free ? score / free.row.score - 1 : null,
    of: rivens.length, rank: rivens.filter((x) => x.row.score > score).length + 1, runs,
    // THE STARTS THE SEARCH WAS GIVEN, counted by the function that gave them
    // (`headlessRivenGainRequest`).
    starts: (typeof headlessBuiltinRivenPlan === "function"
      ? headlessBuiltinRivenPlan(meta, w.id, mod, riven, free ? free.row : null).starts
      : headlessBuiltinStarts(meta, w.id, mod)).length, candidate_runs: preset.candidate_runs || null,
    board_at: boardMeasuredAt(mine) || null, at: (host.now ? host.now() : new Date()).toISOString(),
    ...headlessRivenGrade(score, free ? free.row.score : 0, rivens.length ? rivens[0].row.score : 0) };
}

/// WHAT A VERDICT REPORTS to the appraisal (worker/appraise.js `judged`): its
/// numbers and their terms, never the build or the card it drew.
const headlessVerdictRecord = ({ ok, score, shown, gain, top, of, rank, reason, grade, best, best_riven, runs, starts,
  candidate_runs, board_at, at }) => ({ ok, score, shown, gain, top, of, rank, reason, grade, best, best_riven, runs, starts,
  candidate_runs, board_at, at });

/// Display selection is shared by the image, text fallback and attribution batch.
function headlessUnavailableBoardCard(say) {
  return `<p class="lc-sub">${headlessEsc(say.t("The board could not be reached."))}</p>`;
}

function headlessCardBoard(say, w, ask, rows) {
  const benches = say.meta.benchmarks || [];
  const bench = benches.find(b => b.id === ask.ruler) || benches.find(b => b.primary) || benches[0], ruler = bench?.id || "";
  let entries = [], top = null, hasRivens = false;
  if (ask.kind === "pz") entries = distinctTop(pooledRanking(rankBoard(rows.filter(r => r.benchmark === ruler && !r.riven === !ask.withRiven), [ruler], w.modes)), ask.n, () => "", say.meta);
  else if (ask.kind !== "appraise") {
    const group = pooledRivens(say.meta, w, rows, ruler); top = group.top; hasRivens = !!group.rivens.length;
    entries = distinctTop(placed(group.rivens.filter(x => rivenMatches(x.row.riven, ask.riven)), x => x.row.score || 0), ask.n, () => "", say.meta);
  }
  return { bench, ruler, entries, top, hasRivens, rows: [...new Set([...(top ? [top.row] : []), ...entries.map(x => x.row)])] };
}
/// THE LONG IMAGE'S INSIDE for weapon `w` and `ask` (`headlessCardAsk`), in two
/// steps because its QR code encodes its link: `{ link, wayIn, draw(qrSvg) }`,
/// `draw` answering the HTML of `#card-page` and `wayIn` whether the appraisal's
/// first picture is drawn (its code drawn large, people long-press it).
///
/// `got` is everything fetched: `rows` (the weapon's board rows, every scene),
/// `job` (an appraisal, or null), `verdict` (its replay's, or null), `origin`
/// (the live site), `riven(w, spec)` (a riven's stats, `headlessRivenAnswer`'s
/// shape, or the placeholder a page draws while the engine answers).
function headlessLongCard(say, w, ask, got) {
  const esc = headlessEsc, trF = (s, p) => headlessTrF(say, s, p);
  const { kind, withRiven, code } = ask;
  const { rows = [], job = null, verdict = null, origin } = got;
  const meta = say.meta;
  const selected = headlessCardBoard(say, w, { ...ask, ruler: job ? job.ruler : ask.ruler }, rows);
  const { bench, ruler } = selected;
  const metric = say.t((headlessMetricOf(meta, ((bench || {}).scenario || {}).metric) || {}).label || "");
  const pct = (x) => (x >= 0 ? "+" : "−") + Math.abs(x * 100).toFixed(1) + "%";
  const record = (row) => {
    const t = headlessMeasuredRecord({ ...say, computationRecord: null }, row);
    return t ? `<span class="lc-when">${t}</span>` : "";
  };
  // A BOARD ROW'S RIVEN is registered by its row and named by its shape; a
  // replayed one is the asker's card (`verdict.riven`), nameless so it reads
  // "Riven" as a row's does.
  const defs = {};
  const rivenOf = (id) => {
    const rv = defs[id];
    const r = rv ? { name: "", spec: headlessBoardRivenState(rv) } : verdict && verdict.riven ? { name: "", spec: verdict.riven } : null;
    return { name: r ? r.name : "", section: r ? headlessRivenSection(say, w, r, got.riven(w, r.spec)) : "" };
  };
  const ofRow = (row) => headlessCardOfState(say, headlessBoardRowAxes(say, w, row, defs), w, rivenOf)
    + `<p class="lc-note">${headlessWitnessesHtml(say, got.witnesses?.get(row), origin)}</p>`;
  const path = headlessWeaponPath(meta.weapons || [], w.id);
  const name = headlessWeaponEntryName(meta, w, say.t);
  let title = "", link = "", body = () => "";
  if (verdict) {
    title = trF("{w} · Riven gain", { w: name });
    link = `${origin}${path}/riven-analyst`;
    const who = headlessContributorText(say, job.result.calculator);
    body = () => !verdict.ok ? `<p class="sim-empty">${esc(verdict.reason || "")}</p>`
      : headlessCardBox(`<b class="lc-score">${esc(verdict.shown)}</b><span class="sb-empty">${esc(metric)}</span>${
        verdict.gain == null ? "" : `<b class="lc-gain">${pct(verdict.gain)}</b>`}`, headlessCardOfState(say, verdict.state, w, rivenOf))
      + headlessCardBox(`<span class="sb-h">${esc(say.t("Riven grade"))}</span><b class="lc-score">${verdict.grade}</b><span class="sb-empty">/ 100</span>`,
        headlessRivenGradeNotes(say, verdict).map((x) => `<p class="lc-note">${esc(x)}</p>`).join(""))
      + headlessCardBox(`<span class="sb-h">${esc(say.t("Against the board"))}</span>`,
        `<p class="lc-note">${esc(verdict.top == null ? say.t("The board has no riven-free build of this weapon yet.")
          : trF("The board's best riven-free build: {s}", { s: verdict.top }))}</p>`
        + (verdict.of ? `<p class="lc-note">${esc(trF("Among the {n} rivens the board has measured (each at its best rolls), this card would rank #{k}.", { n: verdict.of, k: verdict.rank }))}</p>` : "")
        + `<p class="sb-empty">${esc(trF("Delivered by {who}. Thank you!", { who }))}</p>`);
  } else if (kind === "appraise") {
    // The submitted riven while the community search is running.
    title = trF("{w} · Riven gain", { w: name });
    link = `${origin}/appraise/${code}`;
    body = () => {
      if (!job) return "";
      const spec = { ...job.riven, polarity: job.riven.polarity || "madurai" };
      return headlessCardBox(`<span class="sb-h">${esc(say.t("Riven gain code"))}</span><b class="lc-score">${esc(code)}</b>`,
        headlessRivenSection(say, w, { name: "", spec }, got.riven(w, spec))
        + `<p class="lc-note">${esc(say.t("Riven submitted. Nona will post the result in the chat after replay."))}</p>`
        + `<p class="sb-empty">${esc(link.replace(/^https?:\/\//, ""))}</p>`);
    };
  } else if (kind === "pz") {
    const shown = selected.entries;
    const mode = (shown[0] || {}).mode;
    title = trF(withRiven ? "{w} · top {n} riven builds" : "{w} · top {n} builds", { w: name, n: shown.length });
    link = `${origin}${path}?bench=${encodeURIComponent(ruler)}&mode=${encodeURIComponent(mode || "base")}&riven=${withRiven ? 1 : 0}`;
    body = () => shown.map((x) => headlessCardBox(`<b class="lc-rank">#${x.rank}</b><b class="lc-score">${esc(headlessCardShown(x.row))}</b><span class="sb-empty">${esc(metric)}${
      x.tied > 1 ? ` · ${esc(trF("{n} builds tie", { n: x.tied }))}` : ""}</span>${record(x.row)}`, ofRow(x.row))).join("");
  } else {
    const g = selected;
    title = trF("{w} · Riven Analyst", { w: name });
    link = `${origin}${path}/riven-analyst`;
    body = () => !g.hasRivens ? "" : (g.top ? headlessCardBox(`<span class="sb-h">${esc(say.t("The board's best riven-free build"))}</span><b class="lc-score">${esc(headlessCardShown(g.top.row))}</b>${record(g.top.row)}`,
      ofRow(g.top.row)) : "")
      + g.entries
        .map((x) => headlessCardBox(`<b class="lc-rank">#${x.rank}</b><b class="lc-score">${esc(headlessCardShown(x.row))}</b>${
        x.gain == null ? "" : `<b class="lc-gain">${pct(x.gain)}</b>`}${record(x.row)}`, ofRow(x.row))).join("");
  }
  const updated = kind === "appraise" ? "" : measuredText(boardMeasuredAt(rows.filter((r) => r.benchmark === ruler)), say.zone);
  // THE SITE'S OWN WORDMARK, as the topbar draws it: the brand is WFSim, and
  // Nona speaks in the line the bot sends with the image, not on it.
  const draw = (qrSvg) => {
    const cards = body();
    return `<header class="lc-top"><span class="brand">WF<span>Sim</span></span><span class="sb-empty">wfsim.app</span></header>
    <h1 class="lc-title">${esc(title)}</h1>
    <div class="sb-empty lc-sub">${esc([bench ? headlessBenchmarkName(say.meta, bench.id, say.t) : "", updated ? trF("updated {t}", { t: updated }) : ""]
      .filter(Boolean).join(" · "))}</div>
    ${cards || `<p class="sim-empty">${esc(say.t("Nothing measured for this weapon yet."))}</p>`}
    <footer class="lc-foot">${kind === "appraise" ? "" : `<div class="lc-qr">${qrSvg ? qrSvg.replace(/^<\?xml[^>]*>/, "") : ""}</div>`}
      <div><b class="lc-slogan">${esc(say.t("The real Simulacrum Prime."))}</b><div class="sb-empty">wfsim.app</div></div></footer>`;
  };
  return { link, wayIn: kind === "appraise" && !verdict, draw };
}

/// NAMES WFSIM HAS RETIRED, old id -> the query that replaces it, or null
/// when nothing does. A caller that learned the old name is told where it went
/// (docs/AGENT.md §"Headless queries"); the row goes whenever WFSim decides.
const HEADLESS_RETIRED = {};

/// The refusal for a name that is not a query: where a retired one went, or
/// that there is no such name.
function headlessUnknown(id) {
  if (Object.prototype.hasOwnProperty.call(HEADLESS_RETIRED, id)) {
    const use = HEADLESS_RETIRED[id];
    return headlessNo("retired", use ? { use, tool: headlessToolName(use) } : {});
  }
  return null;
}

const HEADLESS_WEAPON_ARG = { kind: "string", what: "weapon id; on the page, the one open when omitted" };

const headlessSeatIndex = (v) =>
  v === "exilus" ? HEADLESS_EXILUS : v === "stance" ? HEADLESS_STANCE
    : (Number.isInteger(v) && v >= 0 && v < 10) ? v : -1;

function headlessModFits(m, i) {
  return (i !== HEADLESS_EXILUS || !!m.exilus) && ((i === HEADLESS_STANCE) === !!m.stance);
}

const headlessArcaneSeats = (a) => (Array.isArray(a.seats) && a.seats.length ? a.seats : (a.slot ? [a.slot] : []));

const headlessArcaneEffects = (a, r) => {
  const rk = (a && a.ranks) || [];
  if (!rk.length) return [];
  return rk[Math.max(0, Math.min(rk.length - 1, r))] || [];
};

let headlessShareIxMemo = null;
function headlessShareIndex(meta) {
  if (!headlessShareIxMemo || headlessShareIxMemo.meta !== meta) {
    const to = new Map(), from = new Map();
    const take = (x) => { if (x && x.si != null) { to.set(x.id, x.si); from.set(x.si, x.id); } };
    (meta.weapons || []).forEach((w) => {
      take(w);
      (w.evolutions || []).forEach((t) => (t.options || []).forEach(take));
    });
    Object.values(meta.mod_pools || {}).forEach((list) => (list || []).forEach(take));
    (meta.arcanes || []).forEach(take);
    Object.values(meta.riven_stats || {}).forEach((list) => (list || []).forEach(take));
    headlessShareIxMemo = { meta, index: { to, from } };
  }
  return headlessShareIxMemo.index;
}

function headlessItemAliases(kind, item, locales) {
  const out = [item.id, item.name];
  if (item.name_en) out.push(item.name_en);
  for (const l of locales || []) {
    const t = l && l[kind] && l[kind][item.id];
    if (t) out.push(t);
  }
  for (const e of item.effects || []) out.push(e);
  for (const d of item.desc_ranks || []) out.push(d);
  return out;
}

async function headlessResolveRivenText(meta, w, text, host) {
  if (w.no_riven) return headlessNo("no_riven", { because: "this weapon cannot equip a riven" });
  const pool = (meta.riven_stats || {})[w.riven_class] || [];
  const read = readRivenLines(text, pool, host.names());
  if (read.error) return headlessNo(`riven_${read.error}`, { word: read.word });
  const bonuses = read.lines.filter((x) => !x.malus);
  const maluses = read.lines.filter((x) => x.malus);
  if (bonuses.length < 2 || bonuses.length > 3 || maluses.length > 1) {
    return headlessNo("riven_shape", { because: "a riven needs 2 or 3 bonuses and at most 1 malus" });
  }
  const rank = (meta.riven_rules || {}).max_rank ?? 8;
  const base = await host.api("/api/riven", { weapon: w.id, rank, polarity: "madurai",
    bonuses: bonuses.map((b) => ({ id: b.id, roll: 1 })), malus: maluses[0] ? { id: maluses[0].id, roll: 1 } : null });
  if (!base || base.ok === false) return headlessNo("riven_failed", { because: (base && base.error) || "no answer" });
  if ((base.illegal || []).length) return headlessNo("riven_illegal", { illegal: base.illegal });
  const slots = bonuses.map((b, i) => ({ ...b, slot: String(i) })).concat(maluses.map((m) => ({ ...m, slot: "malus" })));
  const values = [];
  for (const sl of slots) {
    const st = (base.stats || []).find((x) => x.slot === sl.slot);
    if (!st) return headlessNo("riven_unread", { word: sl.word });
    const value = st.unit === "x" ? sl.value : Math.sign(Number(st.shown)) * sl.value;
    const slack = 0.5 * 10 ** -(st.decimals ?? 1) + 1e-9;
    const [min, max] = [Number(st.min), Number(st.max)].sort((a, b) => a - b);
    if (value < min - slack || value > max + slack) {
      return headlessNo("riven_out_of_range", { stat: sl.id, value: sl.value, min: Number(st.min), max: Number(st.max) });
    }
    values.push({ id: sl.id, value, malus: sl.slot === "malus" });
  }
  const malusVal = values.find((s) => s.malus);
  const resolved = await host.api("/api/riven", { weapon: w.id, rank, polarity: "madurai",
    bonuses: values.filter((s) => !s.malus).map(({ id, value }) => ({ id, value })),
    malus: malusVal ? { id: malusVal.id, value: malusVal.value } : null });
  if (!resolved || resolved.ok === false) return headlessNo("riven_failed", { because: (resolved && resolved.error) || "no answer" });
  const rolled = slots.map((sl) => ({ id: sl.id, roll: (resolved.stats || []).find((s) => s.slot === sl.slot)?.roll,
    malus: sl.slot === "malus" }));
  if (rolled.some((s) => !Number.isFinite(s.roll))) return headlessNo("riven_failed", { because: "could not resolve riven rolls" });
  const spec = headlessWithDrafts(meta, {
    bonuses: rolled.filter((x) => !x.malus).map(({ id, roll }) => ({ id, roll })),
    malus: rolled.filter((x) => x.malus).map(({ id, roll }) => ({ id, roll }))[0] || null,
    rank, polarity: "madurai",
  });
  const say = headlessSpeaker({}, {}, "en");
  const name = headlessBoardRivenName(say, { bonuses: spec.bonuses.map((x) => x.id), malus: spec.malus ? spec.malus.id : null });
  return {
    ok: true, name, spec,
    summary: {
      name: resolved.name || name, shape: spec.shape, rank,
      lines: slots.map((sl) => (resolved.stats || []).find((s) => s.slot === sl.slot)?.text).filter(Boolean),
      bonuses: spec.bonuses.map((b) => ({ id: b.id, roll: Math.round(b.roll * 1000) / 1000 })),
      malus: spec.malus ? { id: spec.malus.id, roll: Math.round(spec.malus.roll * 1000) / 1000 } : null,
    },
  };
}

function headlessShareCode(meta, w, axes, rivenEntry) {
  if (typeof useHeadlessShareHost === "function") {
    const say = headlessSpeaker({}, {}, "en");
    useHeadlessShareHost({
      index: headlessShareIndex(meta),
      evoPrefixFor: (wid) => {
        const x = headlessWeaponOf(meta, wid);
        const first = (((x && x.evolutions) || [])[0]?.options || [])[0];
        return first && first.id.startsWith(wid + "_") ? wid + "_" : "";
      },
      rivenName: (rv) => headlessBoardRivenName(say, rv),
    });
  }
  const card = headlessModOf(meta);
  const arcanesById = new Map((meta.arcanes || []).map((a) => [a.id, a]));
  const slots = (axes.slots || []).map((s) => {
    if (!s || !s.mod) return 0;
    if (s.mod === "riven:link") return "~0";
    const m = card(s.mod);
    return (m && s.rank != null && s.rank !== m.max_rank) ? [s.mod, "", s.rank] : s.mod;
  });
  const arcs = (axes.arcane || []).filter((a) => a && a !== "none").map((a, i) => {
    const def = arcanesById.get(a);
    const rank = (axes.arcaneRank || [])[i];
    return (def && rank != null && rank !== def.max_rank) ? [a, rank] : a;
  });
  const firstEvo = (((w && w.evolutions) || [])[0]?.options || [])[0];
  const pre = firstEvo && firstEvo.id.startsWith(w.id + "_") ? w.id + "_" : "";
  const evos = (w.evolutions || []).map((t) => {
    const id = (axes.evoSel || {})[t.tier];
    return id ? (pre && id.startsWith(pre) ? id.slice(pre.length) : id) : "";
  });
  while (evos.length && !evos[evos.length - 1]) evos.pop();
  const rivens = rivenEntry ? [[
    rivenEntry.name, rivenEntry.spec.shape, rivenEntry.spec.rank ?? 8, "M",
    rivenEntry.spec.bonuses.map((b) => [b.id, r3(b.roll)]),
    rivenEntry.spec.malus ? [rivenEntry.spec.malus.id, r3(rivenEntry.spec.malus.roll)] : 0,
  ]] : [];
  const dv = headlessDefaultValence(meta, w.id, null);
  const md = axes.mode && axes.mode !== headlessDefaultMode(meta, w.id, null) ? axes.mode : 0;
  const val = axes.valence && (axes.valence.element !== dv.element || axes.valence.bonus !== dv.bonus)
    ? [axes.valence.element, r3(axes.valence.bonus)] : 0;
  const da = headlessDefaultAssembly(meta, w.id, null);
  const asm = axes.assembly && da
    && (axes.assembly.grip !== da.grip || axes.assembly.loader !== da.loader || axes.assembly.link !== da.link)
    ? (axes.assembly.link ? [axes.assembly.grip, axes.assembly.link, "link"] : [axes.assembly.grip, axes.assembly.loader]) : 0;
  const payload = [2, w.id, 0, slots, arcs, evos, rivens, 0, 0, md, val, asm];
  while (payload.length > 9 && !payload[payload.length - 1]) payload.pop();
  const forms = [[SHARE_V_B62, packV4(payload)], [SHARE_V_B62_WIDE, packV5(payload)], [SHARE_V_TEXT, packV3(payload)]]
    .filter(([, t]) => t != null)
    .map(([v, t]) => v + t);
  if (forms.length) return forms.sort((a, b) => a.length - b.length)[0];
  return SHARE_V_PLAIN + b64urlEnc(new TextEncoder().encode(JSON.stringify(payload)));
}

function headlessFindMods({ weapon, query = "", slot, limit = 12 }, host) {
  const w = headlessWeapon(host, weapon);
  if (w.ok === false) return w;
  const meta = host.meta();
  const card = headlessModOf(meta);
  const onScreen = host.screen_weapon() === w.id;
  const pool = onScreen && host.screen_mods ? host.screen_mods() : (w.mods || []).map(card).filter(Boolean);
  const i = slot == null ? null : headlessSeatIndex(slot);
  const locales = host.names();
  const q = String(query || "").normalize("NFKC");
  const hits = pool.filter((m) => (i == null || headlessModFits(m, i))
    && (!q || headlessHit(headlessItemAliases("mods", m, locales).map((s) => String(s).normalize("NFKC")), q)));
  return {
    weapon: w.id,
    found: hits.length,
    rows: hits.slice(0, limit).map((m) => ({
      id: m.id, name: m.name, polarity: m.polarity, max_rank: m.max_rank,
      drain: onScreen && host.screen_mod_drain ? host.screen_mod_drain(m) : m.drain,
      ...(m.exilus ? { exilus: true } : {}), ...(m.stance ? { stance: true } : {}),
      effects: (m.effects || []).slice(0, 4),
    })),
    ...(hits.length > limit ? { more: hits.length - limit } : {}),
  };
}

function headlessFindArcanes({ weapon, query = "", seat = 0, limit = 12 }, host) {
  const w = headlessWeapon(host, weapon);
  if (w.ok === false) return w;
  const meta = host.meta();
  const poolName = (w.arcane_pools || [])[seat];
  const allowed = w.arcanes;
  const pool = !poolName ? [] : (meta.arcanes || []).filter((a) =>
    a.id !== "none" && headlessArcaneSeats(a).includes(poolName)
    && (allowed ? allowed.includes(a.id) : !(a.equip_classes || []).length || a.equip_classes.includes(w.class)));
  const locales = host.names();
  const q = String(query || "").normalize("NFKC");
  const hits = pool.filter((a) => !q || headlessHit(
    headlessItemAliases("arcanes", a, locales).concat(headlessArcaneEffects(a, a.max_rank))
      .map((s) => String(s).normalize("NFKC")), q));
  return {
    weapon: w.id, seat,
    found: hits.length,
    rows: hits.slice(0, limit).map((a) => ({
      id: a.id, name: a.name, max_rank: a.max_rank,
      effects: headlessArcaneEffects(a, a.max_rank).slice(0, 4),
    })),
    ...(hits.length > limit ? { more: hits.length - limit } : {}),
  };
}

async function headlessBuildLink({ build, exilus, riven }, host) {
  const b = build || host.screen_build();
  if (!b) return headlessNo("missing_argument", { argument: "build", wants: "object" });
  const w = headlessWeapon(host, b.weapon);
  if (w.ok === false) return w;
  const meta = host.meta();
  let rivenEntry = null;
  const cleanMods = (b.mods || []).filter((x) => x && x !== BOARD_RIVEN_SLOT);
  const hadPlaceholder = (b.mods || []).includes(BOARD_RIVEN_SLOT);
  if (riven) {
    const res = await headlessResolveRivenText(meta, w, riven, host);
    if (res.ok === false) return res;
    rivenEntry = res;
  }
  let axes;
  try {
    axes = headlessStateAxes(meta, { ...b, mods: cleanMods }, w.id, exilus);
  } catch (e) {
    return headlessNo("invalid_build", { because: String((e && e.message) || e) });
  }
  if (rivenEntry) {
    const empty = axes.slots.slice(0, 8).findIndex((s) => !s.mod);
    if (empty < 0) {
      return headlessNo("slots_full", {
        because: hadPlaceholder ? "too many mods alongside the riven placeholder"
          : "all 8 main mod slots are occupied; remove one mod to seat the riven",
      });
    }
    axes.slots[empty] = { mod: "riven:link", pol: null, rank: rivenEntry.spec.rank };
  }
  const wire = {
    ...headlessSeat(meta, { weapon: w.id, ...axes }),
    ...(rivenEntry ? { rivens: [{ id: "link", name: rivenEntry.name, spec: rivenEntry.spec }] } : {}),
  };
  const panel = await host.api("/api/panel", wire);
  if (!panel || panel.ok === false) {
    return headlessNo("invalid_build", { because: panel ? panel.error : "no answer" });
  }
  const code = headlessShareCode(meta, w, axes, rivenEntry);
  const url = `${host.origin}${headlessWeaponPath(meta.weapons || [], w.id)}?b=${code}`;
  return {
    weapon: w.id,
    url,
    ...(rivenEntry ? { riven: rivenEntry.summary } : {}),
    note: "Open this link in WFSim to simulate the fight, optimize locally in the browser, or save the build to a WFSim account.",
  };
}
