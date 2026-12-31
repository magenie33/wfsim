// ---- The long image: a weapon's answer laid out to be sent as one picture ----
//
// docs/AGENT.md §"The QQ bot". `/weapons/<Name>/card?kind=pz|zk&ruler=&n=`, a
// zk narrowed by `&has=<stat ids>&malus=<id|any|none>`, a pz of riven builds by
// `&rv=1`. The card itself is `headlessLongCard` (83-headless-card.js), the one the
// bot draws with no page; this route fetches what it shows, draws it in the
// light theme with nothing else on the page, and sets `body[data-card-ready]`
// once every number in it has arrived.

/// A BUILD'S OWN RECORD (`headlessMeasuredRecord`).
const measuredRecordHtml = (row, words = true, weapon = presetWeapon()) => headlessMeasuredRecord(pageSay(), row, words)
  + computationBadge(weapon, row);

/// …SAID ONCE BESIDE A LIST OF THEM, so nobody reads an old record as today's.
function measuredNote() { return tr("This score comes from a WFSim simulation. Re-running the build on the current engine may yield a different score."); }

/// What the address asks for (`headlessCardAsk`).
const cardParams = () => headlessCardAsk(location.search);

/// THE REPLAY (`headlessAppraisalReplay`), the bot's own: the simulation spread
/// over this page's fleet.
const appraisalReplay = (w, job) => headlessAppraisalReplay(pageSay(), w, job, BOARD[w.id] || [],
  { check: (b) => api("/api/board/check", b), simulate: (body) => simulateFleet(body), board: appraisalBoardNow });

const cardBox = (head, body) => headlessCardBox(head, body);

async function renderNonaHelpCard(topic) {
  document.body.removeAttribute("data-card-ready");
  const box=$("card-page"), request=headlessNonaHelpRequest(META);
  const guide=headlessNonaHelp(pageSay(),request ? await api("/api/riven",request) : null,topic);
  box.classList.remove("lc-way-in");
  box.innerHTML=headlessNonaHelpCard(guide,LIVE_ORIGIN);
  document.body.dataset.cardReady="1";
}

/// `ask` is `cardParams()` read BEFORE the weapon opened: opening one restores
/// its saved build, which rewrites the address and takes the query with it.
async function renderCardPage(w, ask) {
  const box = $("card-page");
  if (!box || !w) return;
  document.body.removeAttribute("data-card-ready");
  const { kind, code, result } = ask;
  // AN APPRAISAL NAMES ITS OWN RULER (81-appraisal.js), read from its door.
  const job = kind === "appraise" ? await fetch(`/api/appraise/${encodeURIComponent(code)}${result ? `?result=${result}` : ""}`)
    .then((r) => (r.ok ? r.json() : null)).catch(() => null) : null;
  // AN APPRAISAL'S ANSWER, replayed here with the asker's real rolls — the
  // number a chat is told is this page's, never the searcher's.
  const verdict = kind === "appraise" && job && job.result ? await appraisalReplay(w, job) : null;
  if (verdict) document.body.dataset.verdict = JSON.stringify(headlessVerdictRecord(verdict));
  const target = headlessCardBoard(pageSay(), w, ask, []).ruler;
  if (kind !== "appraise" && !boardHasCell(w.id, target)) {
    await loadBoardRulers(w.id, [target]);
    if (!boardHasCell(w.id, target)) {
      box.innerHTML = headlessUnavailableBoardCard(pageSay());
      document.body.dataset.cardReady = "1";
      return;
    }
  }
  const rows = BOARD[w.id] || [], selected = headlessCardBoard(pageSay(), w, ask, rows);
  const witnesses = kind === "appraise" ? new Map() : await headlessMeasurementWitnesses(w.id, selected.rows, {api,
    names: body => computationCall("/api/computations/names", body)});
  const card = headlessLongCard(pageSay(), w, ask, { rows, job, verdict, witnesses, origin: LIVE_ORIGIN,
    riven: rivenCardGot });
  const qr = kind === "appraise" ? null : await api("/api/qr", { text: card.link });
  // THE CARDS ARE DRAWN ONLY WHEN THEY GO STRAIGHT ONTO THE PAGE: a riven's
  // values arrive into the elements already there, so nothing may sit between.
  box.classList.toggle("lc-way-in", card.wayIn);
  box.innerHTML = card.draw(qr && qr.svg).replace(/ loading="lazy"/g, ' loading="eager"');
  await refreshComputationNames();
  // READY WHEN NOTHING IS STILL ARRIVING: every riven's values, every picture —
  // fetched NOW, since a lazy picture below the fold of a screenshot never is.
  while (rivenCardPending.size) await Promise.allSettled([...rivenCardPending]);
  await Promise.all([...box.querySelectorAll("img")].map((im) => (im.complete ? null
    : new Promise((ok) => { im.onload = ok; im.onerror = ok; }))));
  await Promise.allSettled([...box.querySelectorAll("img")].map((im) => (typeof im.decode === "function" ? im.decode() : null)));
  if (document.fonts && document.fonts.ready) await document.fonts.ready;
  document.body.dataset.cardReady = "1";
}

/// THE CONTRIBUTORS' LONG IMAGE: `/contributors/card?n=` the three rankings'
/// first `n`, or `?name=` one person's place and points on each — the rows
/// drawn as the ranking page draws them (`17-account.js`), a name only for an
/// account that agreed to show it.
async function renderContributorsCard() {
  const box = $("card-page");
  if (!box) return;
  document.body.removeAttribute("data-card-ready");
  const p = new URLSearchParams(location.search);
  const name = (p.get("name") || "").trim();
  const n = Math.max(1, Math.min(HEADLESS_CARD_MAX, Math.round(Number(p.get("n"))) || 5));
  const get = (q) => fetch(`/api/contributors${q}`).then((r) => (r.ok ? r.json() : null)).catch(() => null);
  const periods = [["week", "week", "Weekly ranking"], ["recent", "recent", "Monthly ranking"], ["all", "points", "All-time ranking"]];
  const num = (x) => escHtml((x || 0).toLocaleString(accountLocale()));
  let title, body, computing = 0;
  if (name) {
    const r = await get(`?name=${encodeURIComponent(name)}`);
    const me = r && r.person;
    computing = (r && r.computing) || 0;
    title = trF("{name}'s contribution", { name });
    body = !me ? `<p class="sim-empty">${escHtml(tr("Nobody on the ranking shows that name."))}</p>`
      : `<div class="lc-sub">${contributorRankBar(me.contributor_rank)}</div><div class="rank-who lc-sub">${identityMarks(me)}</div>`
        + periods.map(([id, key, label]) => {
          const of = me.rank_totals && me.rank_totals[id] > 0 ? `<span class="lc-of"> / ${num(me.rank_totals[id])}</span>` : "";
          return cardBox(`<span class="sb-h">${aT(label)}</span>`,
            me.ranks[id] ? `<div class="lc-head"><b class="lc-rank">#${num(me.ranks[id])}${of}</b><b class="lc-score">${num(me[key])}</b><span class="sb-empty">${aT("Points")}</span></div>`
              : `<p class="sb-empty">${aT("Not on this ranking yet.")}</p>`);
        }).join("");
  } else {
    const all = await Promise.all(periods.map(([id]) => get(id === "all" ? "" : `?period=${id}`)));
    computing = (all[0] && all[0].computing) || 0;
    title = tr("Contribution ranking");
    body = periods.map(([, key, label], i) => {
      const rows = ((all[i] && all[i].contributors) || []).slice(0, n);
      const total = all[i] && all[i].total;
      const head = `<span class="sb-h">${aT(label)}</span>${total > 0 ? `<span class="lc-when">${escHtml(contributorsCountText(total))}</span>` : ""}`;
      return cardBox(head, rows.length
        ? `<ol class="rank-list">${rows.map((c, k) => `<li class="rank-row${k < 3 ? " top" : ""}${contributorRowMark(c)}">${
          contributorRowInner(c, k, c[key] || 0, false)}</li>`).join("")}</ol>`
        : `<p class="sb-empty">${aT("Nobody yet.")}</p>`);
    }).join("");
  }
  const link = `${LIVE_ORIGIN}/contributors`;
  const qr = await api("/api/qr", { text: link });
  box.innerHTML = `<header class="lc-top"><span class="brand">WF<span>Sim</span></span><span class="sb-empty">wfsim.app</span></header>
    <h1 class="lc-title">${escHtml(title)}</h1>
    <div class="sb-empty lc-sub">${computing ? escHtml(trF("{n} devices are computing WFSim together right now", { n: computing })) : ""}</div>
    ${body}
    <footer class="lc-foot"><div class="lc-qr">${qr && qr.svg ? qr.svg.replace(/^<\?xml[^>]*>/, "") : ""}</div>
      <div><b class="lc-slogan">${escHtml(tr("The real Simulacrum Prime."))}</b><div class="sb-empty">wfsim.app</div></div></footer>`;
  document.body.dataset.cardReady = "1";
}
