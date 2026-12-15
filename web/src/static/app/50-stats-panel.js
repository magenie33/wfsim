// ---- Stats panel: merged buckets, each explained by source ----

/// WHAT THE PANEL ON SCREEN WAS BUILT FROM. Null until the first one lands.
let panelKey = null;

/// The build, as a value. Same idea as `simKey`: a key DERIVED from the state,
/// never a hand-listed set of things that ought to trigger a refresh.
const buildKey = () =>
  JSON.stringify([$("weapon").value, slots, arcanes, arcaneRanks, evoSel, rivenPayload(),
                  assembly]);

/// THE PANEL REFRESHES BECAUSE THE BUILD CHANGED, not because a control
/// remembered to say so.
///
/// Making every mutation responsible for calling `refreshPanel` is N places to
/// get right: the picker redraws its own slots while the panel — and the sim's
/// buff bar — keeps showing the previous arcane until an unrelated edit happens
/// to
/// refresh them (reported 2026-08-05). Fixing that one site would have left the
/// same trap for the next control someone adds.
///
/// So the trigger is derived instead. After any interaction anywhere, if the
/// build no longer matches what the panel was built from, the panel is rebuilt.
/// A control cannot forget, because it is never asked: this is the same rule
/// `check_gain_freshness` already asserts for the gain scan — the cache key is
/// DERIVED from the thing it describes, never a copy of it maintained by hand.
///
/// The explicit calls that remain are not redundant belt-and-braces; they make
/// the refresh IMMEDIATE rather than waiting for the next event. This is what
/// makes it CORRECT.
function panelWatchdog() {
  // After the handler that caused it, not during — a click that mutates state
  // runs its own listener first.
  setTimeout(() => {
    if (panelKey !== null && buildKey() !== panelKey) refreshPanel();
  }, 0);
}
for (const ev of ["click", "change", "input", "keyup"]) {
  document.addEventListener(ev, panelWatchdog, true);
}

let panelTimer = null;
let panelGeneration = 0;

function renderCoverageDiagram(finalGeom, baseGeom, compact) {
  const g = finalGeom;
  if (!g || typeof g !== "object") return "";
  const b = baseGeom && typeof baseGeom === "object" ? baseGeom : null;
  const W = 280;
  const H = compact ? 54 : 68;
  const cy = H / 2;
  const px = 22;
  const n1 = (v) => Number(Number(v || 0).toFixed(2));
  const out = [];
  const push = (s) => out.push(s);

  for (let gx = 48; gx < W - 12; gx += 36) {
    push(`<line class="cov-grid" x1="${gx}" y1="4" x2="${gx}" y2="${H - 4}"/>`);
  }
  push(`<line class="cov-axis" x1="${px}" y1="${cy}" x2="${W - 10}" y2="${cy}"/>`);

  const playerNode = () =>
    `<circle class="cov-you" cx="${px}" cy="${cy}" r="4.2"/>` +
    `<line class="cov-face" x1="${px + 4}" y1="${cy}" x2="${px + 9}" y2="${cy}"/>`;
  const foeNode = (x, y, primary) =>
    `<circle class="cov-foe${primary ? " cov-foe-main" : ""}" cx="${x.toFixed(1)}" cy="${y.toFixed(1)}" r="${primary ? 3.8 : 2.9}"/>`;
  const wedgePath = (ox, oy, radPx, halfDeg) => {
    const a = (Math.min(72, Math.max(8, halfDeg)) * Math.PI) / 180;
    const x1 = ox + radPx * Math.cos(-a);
    const y1 = oy + radPx * Math.sin(-a);
    const x2 = ox + radPx * Math.cos(a);
    const y2 = oy + radPx * Math.sin(a);
    return `M ${ox.toFixed(1)} ${oy.toFixed(1)} L ${x1.toFixed(1)} ${y1.toFixed(1)} A ${radPx.toFixed(1)} ${radPx.toFixed(1)} 0 0 1 ${x2.toFixed(1)} ${y2.toFixed(1)} Z`;
  };
  const arcOnly = (ox, oy, radPx, halfDeg) => {
    const a = (Math.min(72, Math.max(8, halfDeg)) * Math.PI) / 180;
    const x1 = ox + radPx * Math.cos(-a);
    const y1 = oy + radPx * Math.sin(-a);
    const x2 = ox + radPx * Math.cos(a);
    const y2 = oy + radPx * Math.sin(a);
    return `M ${x1.toFixed(1)} ${y1.toFixed(1)} A ${radPx.toFixed(1)} ${radPx.toFixed(1)} 0 0 1 ${x2.toFixed(1)} ${y2.toFixed(1)}`;
  };
  const maxHalf = cy - (compact ? 5 : 6);
  const halfPx = (wM) => { const w = Number(wM || 0); return w <= 0 ? 0 : Math.min(maxHalf, Math.max(2.6, 1.8 + Math.pow(w, 0.72) * 5.2)); };
  const corridorPath = (xs, xg, xe, h0, h1) => {
    const bow = Math.min(7, h1 * 0.36);
    return `M ${xs.toFixed(1)} ${(cy - h0).toFixed(1)} L ${xg.toFixed(1)} ${(cy - h1).toFixed(1)} L ${xe.toFixed(1)} ${(cy - h1).toFixed(1)} Q ${(xe + bow).toFixed(1)} ${cy.toFixed(1)} ${xe.toFixed(1)} ${(cy + h1).toFixed(1)} L ${xg.toFixed(1)} ${(cy + h1).toFixed(1)} L ${xs.toFixed(1)} ${(cy + h0).toFixed(1)} Z`;
  };
  const rayHalfAt = (xs, xg, h0, h1, x) => (x <= xg && xg > xs + 0.5 ? h0 + (h1 - h0) * ((x - xs) / (xg - xs)) : h1);
  const widthTag = (rw) => {
    if (!rw) return "";
    const fM = Number(rw.focus_initial_m || 0), sM = Number(rw.start_m || 0), eM = Number(rw.end_m || sM);
    if (fM > eM + 0.05) return `W ${n1(fM)}→${n1(eM)} m`;
    return Math.abs(eM - sM) >= 0.05 ? `W ${n1(sM)}→${n1(eM)} m` : (eM > 0 ? `W ${n1(eM)} m` : "");
  };
  const drawRay = (xs, xe, spanM, rw, baseRw, baseXe, baseSpanM, lineCls) => {
    const sM = rw ? Number(rw.start_m || 0) : 0, eM = rw ? Number(rw.end_m || sM) : 0, fM = rw ? Number(rw.focus_initial_m || 0) : 0;
    if (!rw || Math.max(sM, eM, fM) <= 0) {
      if (lineCls) push(`<line class="${lineCls}" x1="${xs.toFixed(1)}" y1="${cy}" x2="${xe.toFixed(1)}" y2="${cy}"/>`);
      return null;
    }
    if (fM > eM + 0.05) { const hf = halfPx(fM); push(`<path class="cov-wave-focus" d="${corridorPath(xs, xs, xe, hf, hf)}"/>`); }
    const h0 = halfPx(sM), h1 = halfPx(eM), gM = Number(rw.grow_m || 0);
    const gFrac = Math.abs(eM - sM) >= 0.05 ? (spanM > 0 && gM > 0 ? Math.min(1, Math.max(0.14, gM / spanM)) : 0.6) : 0;
    const xg = xs + (xe - xs) * gFrac;
    if (baseRw && baseXe != null) {
      const bsM = Number(baseRw.start_m || 0), beM = Number(baseRw.end_m || bsM), bgM = Number(baseRw.grow_m || 0), bSpan = baseSpanM || spanM;
      const bgFrac = Math.abs(beM - bsM) >= 0.05 ? (bSpan > 0 && bgM > 0 ? Math.min(1, Math.max(0.14, bgM / bSpan)) : 0.6) : 0;
      const bxg = xs + (baseXe - xs) * bgFrac;
      if (Math.abs(xe - baseXe) > 1.5 || Math.abs(xg - bxg) > 1.5 || Math.abs(eM - beM) > 0.05) {
        push(`<path class="cov-wave-base" d="${corridorPath(xs, bxg, baseXe, halfPx(bsM), halfPx(beM))}"/>`);
      }
    }
    push(`<path class="cov-wave" d="${corridorPath(xs, xg, xe, h0, h1)}"/>`);
    if (h1 >= 4.2 && xe - xs >= 34) {
      const xc = Math.min(xe - 7, Math.max(xg + 4, xs + (xe - xs) * 0.72)), hc = rayHalfAt(xs, xg, h0, h1, xc);
      push(`<line class="cov-caliper" x1="${xc.toFixed(1)}" y1="${(cy - hc).toFixed(1)}" x2="${xc.toFixed(1)}" y2="${(cy + hc).toFixed(1)}"/>`);
      push(`<line class="cov-caliper" x1="${(xc - 2.2).toFixed(1)}" y1="${(cy - hc).toFixed(1)}" x2="${(xc + 2.2).toFixed(1)}" y2="${(cy - hc).toFixed(1)}"/>`);
      push(`<line class="cov-caliper" x1="${(xc - 2.2).toFixed(1)}" y1="${(cy + hc).toFixed(1)}" x2="${(xc + 2.2).toFixed(1)}" y2="${(cy + hc).toFixed(1)}"/>`);
    }
    if (lineCls) push(`<line class="${lineCls}" x1="${xs.toFixed(1)}" y1="${cy}" x2="${xe.toFixed(1)}" y2="${cy}"/>`);
    return { h0, h1, xg };
  };

  let scaleText = "";
  const wLabel = widthTag(g.ray_width);
  if (g.is_melee && (g.melee_sweep_m > 0 || (!g.blast_radius_m && !g.ray_width))) {
    const finM = Math.max(0.5, Number(g.melee_sweep_m || g.range_m || 2.5));
    const baseM = b ? Number(b.melee_sweep_m || b.range_m || finM) : finM;
    const waveReachM = g.ray_width ? Number(g.ray_width.reach_m || 20) : 0;
    const maxM = Math.max(6, finM * 1.18, baseM * 1.18);
    const maxPx = Math.min(g.ray_width ? 82 : W - px - 24, (H * 0.44) / Math.sin((52 * Math.PI) / 180) * (g.ray_width ? 1.2 : 1.35));
    const s = maxPx / maxM, rFin = Math.max(16, finM * s);
    if (g.ray_width) {
      const wxEnd = W - 20, band = drawRay(px + 4, wxEnd, waveReachM, g.ray_width, b?.ray_width, wxEnd, waveReachM, "cov-pierce");
      if (band) {
        const off1 = Math.min(band.h1 * 0.5, maxHalf - 4);
        push(foeNode(px + 4 + (wxEnd - px - 4) * 0.56, cy - off1, false));
        push(foeNode(px + 4 + (wxEnd - px - 4) * 0.84, cy + off1 * 0.85, false));
      }
    }
    if (b && Math.abs(finM - baseM) > 0.05) {
      const rBase = Math.max(12, baseM * s);
      push(`<path class="cov-base" d="${arcOnly(px, cy, rBase, 50)}"/>`);
    }
    push(`<path class="cov-sweep" d="${wedgePath(px, cy, rFin, 50)}"/>`);
    const nFoes = Math.min(5, Math.max(2, Number(g.melee_max_targets || 3)));
    for (let i = 0; i < nFoes; i++) {
      const frac = nFoes === 1 ? 0 : (i / (nFoes - 1)) * 2 - 1;
      const ang = (frac * 34 * Math.PI) / 180;
      const d = rFin * (0.58 + 0.24 * ((i + 1) % 2));
      push(foeNode(px + d * Math.cos(ang), cy + d * Math.sin(ang), i === Math.floor(nFoes / 2)));
    }
    if (g.blast_radius_m > 0) {
      const br = Math.min(cy - 5, Math.max(8, g.blast_radius_m * s * 0.75));
      push(`<circle class="cov-aoe" cx="${(px + rFin * 0.72).toFixed(1)}" cy="${cy}" r="${br.toFixed(1)}"/>`);
    }
    scaleText = wLabel ? `${n1(finM)} m · ${wLabel}` : `${n1(finM)} m`;
  } else if (g.tendrils || g.extra_beams) {
    const isTendril = !!g.tendrils;
    const count = isTendril ? Number(g.tendrils.max) : Math.max(1, Number(g.extra_beams.count) - 1);
    const acqDeg = isTendril ? Number(g.tendrils.acquire_deg || 40) : Number(g.extra_beams.acquire_deg || 15);
    const mainM = Number(g.range_m || (isTendril ? g.tendrils.range_m : g.extra_beams.range_m) || 20);
    const subM = Number(isTendril ? g.tendrils.range_m : g.extra_beams.range_m) || mainM;
    const baseMainM = b ? Number(b.range_m || mainM) : mainM;
    const baseSubM = b ? Number((isTendril ? b.tendrils?.range_m : b.extra_beams?.range_m) || baseMainM) : subM;
    const maxM = Math.max(28, mainM * 1.12, subM * 1.12);
    const spanPx = W - px - 22;
    const s = spanPx / maxM;
    const rMain = Math.max(34, mainM * s);
    const rSub = Math.max(30, subM * s);
    const halfVis = Math.min(34, Math.max(14, acqDeg * 0.62));
    push(`<path class="cov-cone" d="${wedgePath(px, cy, rSub, halfVis)}"/>`);
    if (b && (Math.abs(subM - baseSubM) > 0.1 || Math.abs(mainM - baseMainM) > 0.1)) {
      push(`<path class="cov-base" d="${arcOnly(px, cy, Math.max(22, baseSubM * s), halfVis)}"/>`);
    }
    const tx = px + rMain;
    const btx = px + Math.max(24, baseMainM * s);
    const slots = [];
    const shown = Math.min(6, count);
    for (let i = 0; i < shown; i++) {
      const side = i % 2 === 0 ? -1 : 1;
      const tier = Math.floor(i / 2) + 1;
      const maxTiers = Math.ceil(shown / 2) || 1;
      const deg = side * ((tier / maxTiers) * Math.min(30, Math.max(13, halfVis * 0.88)));
      slots.push(deg);
    }
    for (let i = 0; i < slots.length; i++) {
      const rad = (slots[i] * Math.PI) / 180;
      const dist = rSub * (0.86 + 0.08 * (i % 2));
      const fx = px + dist * Math.cos(rad);
      const fy = cy + dist * Math.sin(rad);
      const cpx = px + dist * 0.48;
      const cpy = cy + (fy - cy) * 0.25;
      push(`<path class="cov-tendril" d="M ${px + 4} ${cy} Q ${cpx.toFixed(1)} ${cpy.toFixed(1)} ${fx.toFixed(1)} ${fy.toFixed(1)}"/>`);
      push(foeNode(fx, fy, false));
    }
    drawRay(px + 4, tx, mainM, g.ray_width, b?.ray_width, btx, baseMainM, "cov-beam");
    push(foeNode(tx, cy, true));
    scaleText = wLabel ? `${n1(Math.max(mainM, subM))} m · ${wLabel}` : `${n1(Math.max(mainM, subM))} m`;
  } else if (g.chain) {
    const mainM = Math.min(60, Number(g.range_m || 28));
    const hopM = Number(g.chain.range_m || 8);
    const hops = Math.min(5, Math.max(1, Number(g.chain.hops || 1)));
    const baseMainM = b ? Math.min(60, Number(b.range_m || mainM)) : mainM;
    const maxM = Math.max(36, mainM + hopM * Math.min(2.2, hops * 0.75) + 4);
    const s = (W - px - 22) / maxM;
    const tx = px + Math.max(40, mainM * s);
    const btx = px + Math.max(28, baseMainM * s);
    if (b && Math.abs(mainM - baseMainM) > 0.1) {
      push(`<line class="cov-base" x1="${btx.toFixed(1)}" y1="${cy - 10}" x2="${btx.toFixed(1)}" y2="${cy + 10}"/>`);
    }
    if (g.blast_radius_m > 0) {
      const br = Math.min(cy - 5, Math.max(7, g.blast_radius_m * s * 1.4));
      if (b && b.blast_radius_m > 0 && Math.abs(g.blast_radius_m - b.blast_radius_m) > 0.05) {
        const bbr = Math.min(cy - 5, Math.max(5, b.blast_radius_m * s * 1.4));
        push(`<circle class="cov-base" cx="${tx.toFixed(1)}" cy="${cy}" r="${bbr.toFixed(1)}"/>`);
      }
      push(`<circle class="cov-aoe" cx="${tx.toFixed(1)}" cy="${cy}" r="${br.toFixed(1)}"/>`);
    }
    drawRay(px + 4, tx, mainM, g.ray_width, b?.ray_width, btx, baseMainM, "cov-beam");
    const hopPx = Math.max(20, Math.min(42, hopM * s * 1.25));
    if (g.chain.fanout) {
      for (let i = 0; i < hops; i++) {
        const ang = (((i - (hops - 1) / 2) / Math.max(1, hops - 1)) * 110 * Math.PI) / 180;
        const hx = Math.min(W - 14, tx + hopPx * Math.cos(ang));
        const hy = Math.max(8, Math.min(H - 8, cy + hopPx * 0.85 * Math.sin(ang)));
        push(`<line class="cov-chain" x1="${tx.toFixed(1)}" y1="${cy}" x2="${hx.toFixed(1)}" y2="${hy.toFixed(1)}"/>`);
        push(foeNode(hx, hy, false));
      }
    } else {
      let cx0 = tx;
      let cy0 = cy;
      for (let i = 0; i < hops; i++) {
        const dir = i % 2 === 0 ? -1 : 1;
        const nx = Math.min(W - 14, cx0 + hopPx * 0.78);
        const ny = Math.max(9, Math.min(H - 9, cy + dir * (11 + (i % 3) * 4)));
        const mx = (cx0 + nx) / 2;
        const my = (cy0 + ny) / 2 + dir * 4;
        push(`<polyline class="cov-chain" points="${cx0.toFixed(1)},${cy0.toFixed(1)} ${mx.toFixed(1)},${my.toFixed(1)} ${nx.toFixed(1)},${ny.toFixed(1)}"/>`);
        push(foeNode(nx, ny, false));
        cx0 = nx;
        cy0 = ny;
      }
    }
    push(foeNode(tx, cy, true));
    scaleText = wLabel
      ? `${n1(mainM)} m + ${g.chain.hops}×${n1(hopM)} m · ${wLabel}`
      : `${n1(mainM)} m + ${g.chain.hops}×${n1(hopM)} m`;
  } else if (g.blast_radius_m > 0 || g.submunitions) {
    const radM = Number(g.blast_radius_m || 0);
    const baseRadM = b ? Number(b.blast_radius_m || 0) : radM;
    const sub = g.submunitions;
    const subM = sub ? Number(sub.radius_m || 0) : 0;
    const refMaxR = Math.max(8.5, radM * 1.25, baseRadM * 1.25, (radM + subM) * 1.15);
    const maxRpx = cy - 5;
    const rScale = maxRpx / refMaxR;
    const tx = sub ? 156 : 172;
    const isFieldOnly = !g.radial_radius_m && g.field_radius_m > 0;
    const raySpanM = Number(g.ray_width?.reach_m || g.range_m || g.falloff?.end_m || 25);
    const baseRaySpanM = Number(b?.ray_width?.reach_m || b?.range_m || b?.falloff?.end_m || raySpanM);
    drawRay(px + 4, tx, raySpanM, g.ray_width, b?.ray_width, tx, baseRaySpanM, g.continuous ? "cov-beam" : "cov-ray");
    if (b && baseRadM > 0 && Math.abs(radM - baseRadM) > 0.05) {
      push(`<circle class="cov-base" cx="${tx}" cy="${cy}" r="${Math.max(4, baseRadM * rScale).toFixed(1)}"/>`);
    }
    if (radM > 0) {
      push(`<circle class="cov-aoe${isFieldOnly ? " cov-field" : ""}" cx="${tx}" cy="${cy}" r="${Math.max(5, radM * rScale).toFixed(1)}"/>`);
    }
    if (sub) {
      const cnt = Math.min(6, Math.max(1, Math.round(Number(sub.count || 3))));
      const sr = Math.max(4.5, subM * rScale);
      const orbit = Math.max(11, Math.min(maxRpx - sr + 3, (radM > 0 ? radM * rScale * 0.65 : 8) + sr * 0.75));
      for (let i = 0; i < cnt; i++) {
        const ang = -Math.PI / 2 + (i * 2 * Math.PI) / cnt + 0.35;
        const sx = tx + orbit * Math.cos(ang);
        const sy = Math.max(sr + 3, Math.min(H - sr - 3, cy + orbit * 0.78 * Math.sin(ang)));
        push(`<line class="cov-sub-link" x1="${tx}" y1="${cy}" x2="${sx.toFixed(1)}" y2="${sy.toFixed(1)}"/>`);
        push(`<circle class="cov-sub" cx="${sx.toFixed(1)}" cy="${sy.toFixed(1)}" r="${sr.toFixed(1)}"/>`);
      }
    }
    push(foeNode(tx, cy, true));
    const radTag = radM > 0 ? `R ${n1(radM)} m` : `×${sub.count} R ${n1(subM)} m`;
    scaleText = wLabel ? `${wLabel} · ${radTag}` : radTag;
  } else if (g.ray_width && (g.infinite_body_punch_through || g.punch_through_m > 0)) {
    const inf = !!g.infinite_body_punch_through;
    const reachM = Number(g.ray_width.reach_m || (g.range_m != null && g.range_m <= 150 ? g.range_m : 0) || g.falloff?.end_m || 30);
    const baseReachM = Number(b?.ray_width?.reach_m || (b?.range_m != null && b.range_m <= 150 ? b.range_m : 0) || b?.falloff?.end_m || reachM);
    const maxM = Math.max(24, reachM * 1.12, baseReachM * 1.12);
    const xs = px + 4;
    const xe = px + Math.max(72, (W - px - 20) * (reachM / maxM));
    const bxe = px + Math.max(54, (W - px - 20) * (baseReachM / maxM));
    const band = drawRay(xs, xe, reachM, g.ray_width, b?.ray_width, bxe, baseReachM, "cov-pierce");
    const wide = Number(g.ray_width.end_m || 0) >= 1.0 && band;
    const tMain = xs + (xe - xs) * 0.38;
    push(foeNode(tMain, cy, true));
    const extra = inf ? 3 : Number(g.punch_through_m || 0) >= 1.8 ? 2 : 1;
    for (let i = 1; i <= extra; i++) {
      const fx = tMain + ((xe - tMain - 8) * i) / (extra + 0.25);
      const hHere = band ? rayHalfAt(xs, band.xg, band.h0, band.h1, fx) : 0;
      const lateral = wide ? (i % 2 === 1 ? -1 : 1) * Math.min(hHere * 0.54, maxHalf - 4) : 0;
      push(foeNode(fx, cy + lateral, false));
    }
    const ptTag = inf ? "∞" : `+${n1(g.punch_through_m)} m`;
    scaleText = wLabel ? `${wLabel} · ${ptTag}` : ptTag;
  } else if (g.infinite_body_punch_through || g.punch_through_m > 0) {
    const inf = !!g.infinite_body_punch_through;
    const ptM = inf ? 5 : Number(g.punch_through_m || 0);
    const basePtM = b ? (b.infinite_body_punch_through ? 5 : Number(b.punch_through_m || 0)) : ptM;
    const t1 = 112;
    const maxPtPx = W - t1 - 24;
    const ptScale = maxPtPx / Math.max(3.5, ptM * 1.15, basePtM * 1.15);
    const piercePx = inf ? maxPtPx : Math.max(24, ptM * ptScale);
    if (b && !inf && Math.abs(ptM - basePtM) > 0.05) {
      const bEnd = t1 + Math.max(0, basePtM * ptScale);
      push(`<line class="cov-base" x1="${bEnd.toFixed(1)}" y1="${cy - 9}" x2="${bEnd.toFixed(1)}" y2="${cy + 9}"/>`);
    }
    push(`<line class="cov-ray" x1="${px + 4}" y1="${cy}" x2="${t1}" y2="${cy}"/>`);
    push(`<line class="cov-pierce" x1="${t1}" y1="${cy}" x2="${(t1 + piercePx).toFixed(1)}" y2="${cy}"/>`);
    push(foeNode(t1, cy, true));
    const extraFoes = inf ? 3 : ptM >= 1.8 ? 2 : 1;
    for (let i = 1; i <= extraFoes; i++) {
      const fx = t1 + (piercePx * i) / (extraFoes + 0.35);
      push(foeNode(fx, cy, false));
    }
    scaleText = inf ? "∞" : `+${n1(ptM)} m`;
  } else {
    const hasHardCap = g.range_m != null && (g.continuous || g.range_m <= 150);
    const reachM = hasHardCap ? Number(g.range_m) : g.falloff ? Number(g.falloff.end_m) : g.ray_width?.reach_m ? Number(g.ray_width.reach_m) : null;
    const baseReachM = b && b.range_m != null && (b.continuous || b.range_m <= 150)
      ? Number(b.range_m)
      : b?.ray_width?.reach_m
        ? Number(b.ray_width.reach_m)
        : reachM;
    const maxM = reachM ? Math.max(32, reachM * 1.15, (baseReachM || 0) * 1.15) : 1;
    const tx = reachM ? px + Math.max(44, (W - px - 24) * (reachM / maxM)) : 168;
    const btx = reachM && baseReachM ? px + Math.max(30, (W - px - 24) * (baseReachM / maxM)) : tx;
    if (b && reachM && baseReachM && Math.abs(reachM - baseReachM) > 0.1) {
      push(`<line class="cov-base" x1="${btx.toFixed(1)}" y1="${cy - 9}" x2="${btx.toFixed(1)}" y2="${cy + 9}"/>`);
    }
    const band = drawRay(px + 4, tx, reachM || 25, g.ray_width, b?.ray_width, btx, baseReachM || 25, g.continuous ? "cov-beam" : "cov-ray");
    push(`<line class="cov-stop" x1="${(tx + 4).toFixed(1)}" y1="${cy - 6}" x2="${(tx + 4).toFixed(1)}" y2="${cy + 6}"/>`);
    push(foeNode(tx, cy, true));
    if (band && Number(g.ray_width?.end_m || 0) >= 1.2) {
      const fx = px + 4 + (tx - px - 4) * 0.65;
      const hc = rayHalfAt(px + 4, band.xg, band.h0, band.h1, fx);
      push(foeNode(fx, cy - Math.min(hc * 0.52, maxHalf - 4), false));
    }
    const reachTag = g.falloff ? `${n1(g.falloff.start_m)}–${n1(g.falloff.end_m)} m` : reachM ? `${n1(reachM)} m` : "1×";
    scaleText = wLabel ? `${reachTag} · ${wLabel}` : reachTag;
  }

  push(playerNode());
  if (scaleText) {
    push(`<text class="cov-tag" x="${W - 8}" y="${H - 6}">${escHtml(scaleText)}</text>`);
  }
  return `<div class="cov-viz${compact ? " cov-viz-sm" : ""}" aria-hidden="true"><svg class="cov-svg" viewBox="0 0 ${W} ${H}" preserveAspectRatio="xMidYMid meet">${out.join("")}</svg></div>`;
}
function refreshPanel() {
  const generation = ++panelGeneration;
  markPresetDirty(); // every build change funnels through here
  renderModeApl();
  clearTimeout(panelTimer);
  panelTimer = setTimeout(async () => {
    const body = buildPayload();
    const requestKey = JSON.stringify(body);
    // Recorded where the payload is actually BUILT, so the key always
    // describes what was sent — recording it at call time would go stale
    // inside the debounce window.
    panelKey = buildKey();
    try {
      const r = await api("/api/panel", body);
      if (generation !== panelGeneration) return;
      renderModeApl(r, requestKey);
      renderPanel(r);
      // A BUILD, not the default weapon opened: at least one card seated.
      if (r && r.ok !== false && body.mods && body.mods.length) track("builder.weapon", body.weapon);
    } catch (e) {
      if (generation !== panelGeneration) return;
      renderModeApl({ error: String(e) }, requestKey);
      $("stats-rows").innerHTML = `<div class="error">panel failed: ${escHtml(String(e))}</div>`;
    }
  }, 120);
}

function renderPanel(r) {
  if (!r || r.ok === false) {
    $("stats-rows").innerHTML = `<div class="error">${escHtml(String(r ? r.error : "no data"))}</div>`;
    return;
  }
  $("stats-sub").textContent = `max-rank values · ${r.policy}`;
  // Omitted mechanics can move the result in either direction.
  const wInfo = weaponInfo($("weapon").value) || {};
  const passiveNote = $("stats-passive");
  if (passiveNote) {
    // WHAT THIS WEAPON'S ENTRY DOES NOT MODEL, said in words, above the numbers
    // that omit it. Two sources, one banner: · the
    // PASSIVE flag, for a weapon whose prose passive has no rule yet; ·
    // `unmodeled`, the weapon file's own list — the bulk Incarnon intake
    // writes one line here per base attack part it could not carry, and a
    //     bow's uncharged shot or the Angstrum's explosion is exactly the kind
    //     of gap that makes a complete-looking number wrong.
    // A yaml comment is honest to whoever opens the file and invisible to
    // everyone else, which is not the same as honest.
    const gaps = gapsOf(wInfo).slice();
    if (wInfo.passive_unmodeled) {
      gaps.unshift(tr("this weapon's passive is not modelled yet"));
    }
    // THE WIELDER'S PASSIVE, when it would move these numbers and is not run.
    const holder = ((META && META.warframes) || []).find((f) => f.id === (buildWielder || {}).frame);
    if (holder && holder.weapon_passive_unmodelled) {
      gaps.push(`${holder.name} — ${tr("passive not modelled")}: ${holder.weapon_passive_unmodelled}`);
    }
    passiveNote.hidden = !gaps.length;
    passiveNote.innerHTML = gaps.length
      ? `<div class="unmod-h">◈ ${escHtml(tr("this weapon has unmodelled mechanics — see the limits below"))}</div>`
        // THROUGH `tr`, like the enemy card's gaps. These are OUR sentences,
        // not DE's, so they translate rather than being transcribed — and a
        // line with no entry falls through to the English it was written in,
        // which is the overlay's whole contract. Rendering them raw left a
        // Chinese page with the one paragraph that matters in English.
        // Through `trGap`, which knows a REASON from a sentence: a repeating
        // gap carries its template and parameters, so the overlay translates
        // the template once instead of once per set of numbers.
        // ONCE EACH: a weapon's forms are listed together, and a gap both
        // forms admit is one fact.
        + [...new Set(gaps.map(trGap))].map((g) => `<div class="unmod-l">${escHtml(g)}</div>`).join("")
        + `<div class="unmod-foot"><a href="/scope">${escHtml(tr("Modelling scope & all remaining items →"))}</a></div>`
      : "";
    // …AND THE OPPOSITE ADMISSION, in its own block. A LIVE BUG says the number
    // IS right — measured, reproduced — and that nobody can explain it, so a
    // hotfix could take it away. Filing it under "not modelled" would tell the
    // reader the number is a floor, which is the one thing it is not.
    //
    // The case it exists for: the Laetum's Incarnon form pays Secondary
    // Irradiate's echo at 3.6x the hit while the arcane's own card, on the same
    // screen, prints DE's 180%. A number that departs from the card beside it
    // and says so nowhere reads as a bug, and it was reported as one. VERBATIM, not through `trGap`: these are OUR sentences and
    // they translate, but they carry no template holes.
    const bugs = (wInfo.live_bugs || []).slice();
    if ($("stats-livebug")) {
      $("stats-livebug").hidden = !bugs.length;
      $("stats-livebug").innerHTML = bugs.length
        ? `<div class="unmod-h">⚠ ${escHtml(
            tr("measured on this weapon and unexplained — the engine reproduces what the game does, and a hotfix could change it"))}</div>`
          + bugs.map((b) => `<div class="unmod-l">${escHtml(tr(b))}</div>`).join("")
        : "";
    }
  }
  // A source the row's LOCK is ignoring still lists, struck through and said
  // out loud: "Fire Rate cannot be modified" means this mod's bonus is not in
  // the number above, and a line that looks like every other line claims the
  // opposite.
  const panelSourceLabel = (raw) => {
    const s = String(raw || ""), synth = (n) => !n || (n.includes(" · ") && n.includes(" / "));
    const locTitle = (t) => {
      const fam = (wInfo.riven_family && wInfo.riven_family.toLowerCase() !== wInfo.id) ? wInfo.riven_family : (wInfo.name_en || wInfo.name || "");
      if (!t || !fam || !t.startsWith(fam + " ")) return t || "";
      const fw = (META?.weapons || []).find((x) => (x.name_en || x.name) === fam) || wInfo;
      return `${weaponEntryName(fw)} ${t.slice(fam.length + 1)}`;
    };
    if (s.startsWith(RIVEN_PREFIX)) {
      const ro = typeof isReadOnlyRivenId === "function" && isReadOnlyRivenId(s) ? readOnlyRiven(s) : null;
      if (ro) return locTitle(rivenNames?.[ro.id]?.name) || (!synth(ro.name) ? ro.name : tr("Riven"));
      const owned = typeof loadPresetList === "function" ? loadPresetList(RIVENS, presetWeapon()).find((p) => RIVEN_PREFIX + p.id === s) : null;
      if (owned) return !synth(owned.name) ? owned.name : (locTitle(rivenNames?.[owned.id]?.name) || tr("Riven"));
      const rest = s.slice(RIVEN_PREFIX.length);
      return rest.startsWith("readonly:") || synth(rest) ? tr("Riven") : rest;
    }
    const loc = locTitle(s);
    return loc !== s ? loc : tr(s);
  };
  const srcLine = (s) =>
    `<div class="ssrc${s.ignored ? " sdead" : ""}"${s.ignored ? ` title="${escHtml(tr("ignored — this stat is locked at the weapon's default"))}"` : ""}>${s.value} — ${escHtml(panelSourceLabel(s.mod))}${s.note ? ` <span class="snote">(${s.note})</span>` : ""}${s.ignored ? ` <span class="snote">(${escHtml(tr("ignored"))})</span>` : ""}</div>`;

  // THE MULTIPLICATIVE BUCKET, DRAWN (community request, 2026-08-05: the app
  // does the hard arithmetic and then shows only its answer, so the mechanics
  // stay as murky as they were).
  //
  // Warframe damage is a product of buckets: bonuses inside one bucket ADD,
  // buckets MULTIPLY. Which bucket a mod lands in is the single most useful
  // thing to know about it — adding to a bucket already at +200% is worth far
  // less than opening a new one — and the panel already had every number
  // needed to show it, arranged so you could only infer it.
  //
  // So draw the expression: `40.0 × (1 + 1.65 + 0.60) = 130`. Everything inside
  // one bracket is one bucket, and that shape needs no sentence to explain it.
  // It is the reader's OWN build's arithmetic, which is the thing a wiki cannot
  // give them.
  //
  // ONLY WHEN EVERY TERM IS A FRACTION. Evolution sources send no `frac`
  // because several are flat additions rather than percentages, and a line that
  // rendered them as `+ 0.5` would be asserting arithmetic the engine did not
  // do. Fewer than two terms is left alone as well — `40 × (1 + 1.65)` teaches
  // nothing that `40 → 106` did not.
  const bucketLine = (row) => {
    const src = row.sources || [];
    // A LOCKED row has no arithmetic to draw: its bucket was emptied, so
    // `3.3 × (1 - 0.20) = 3.3` would be a false equation printed in the one
    // place that exists to show the real one.
    if (row.locked_by) return "";
    if (src.length < 2 || !src.every((x) => typeof x.fraction === "number")) return "";
    const base = String(row.base || "").replace(/[^0-9.\-]/g, "");
    if (!base || row.base === "—") return "";
    const terms = src
      .map((x) => `<span class="bterm" title="${escHtml(panelSourceLabel(x.mod))}">${x.fraction.toFixed(2)}</span>`)
      .join(" + ");
    return `<div class="sbucket">${escHtml(base)} × ( 1 + ${terms} ) = <b>${escHtml(row.final)}</b>` +
      ` <span class="bhint" title="${escHtml(
        tr("everything inside the bracket is ONE multiplicative bucket: these add together, and the bucket multiplies against the others"),
      )}">?</span></div>`;
  };

  const fmtTraitParam = (v) => {
    if (v == null || typeof v !== "object") return String(v ?? "");
    if (v.dt) return DT(v.dt);
    if (v.tr) return tr(v.tr);
    if (Array.isArray(v.wf)) {
      const wfs = (META && META.warframes) || [];
      return v.wf.map((id) => {
        const hit = wfs.find((w) => w.id === id);
        return hit ? hit.name : LN("warframes", id, id);
      }).join(" / ");
    }
    if (Array.isArray(v.list)) return v.list.map(fmtTraitParam).join(v.sep || " · ");
    if (v.tpl) return fmtTraitTpl(v.tpl, v.params);
    return String(v);
  };
  const fmtTraitTpl = (tpl, params) => trF(tpl, Object.fromEntries(
    Object.entries(params || {}).map(([k, v]) => [k, fmtTraitParam(v)])));
  const panelVal = (row, v) => row.key === "attack_coverage" ? escHtml(tf(v)) : tr(v);
  const rowLabel = (row) => row.label_tpl ? escHtml(fmtTraitTpl(row.label_tpl, row.label_params)) : tr(row.label);
  const rowSide = (row, v, tpl, params) => tpl ? escHtml(fmtTraitTpl(tpl, params)) : panelVal(row, v);
  const rowNote = (row) => row.note_tpl ? escHtml(fmtTraitTpl(row.note_tpl, row.note_params)) : tr(row.note);
  const valHtml = (row) => Array.isArray(row.shares) && row.shares.length
    ? row.shares.map((x) => `${escHtml(x.share)} ${DT(x.type)}`).join(" / ")
    : rowSide(row, row.final, row.tpl, row.params);
  const rowHtml = (row) => `
    <div class="srow">
      <div class="shead"><span class="sk">${rowLabel(row)}</span>
        <span class="sv">${row.base !== "—" && row.base !== row.final ? `<span class="sbase">${rowSide(row, row.base, row.base_tpl, row.base_params)}</span> → ` : ""}<b>${valHtml(row)}</b></span></div>
      ${row.diagram ? renderCoverageDiagram(row.diagram.final, row.diagram.base, false) : ""}
      ${row.rule ? `<div class="srowrule" title="${escHtml(tr("the rule this weapon is computed under: how the bonus combines, what base it reads, and which attack parts take it"))}">▸ ${escHtml(row.rule)}</div>` : ""}
      ${row.note ? `<div class="srownote">⚙ ${rowNote(row)}</div>` : ""}
      ${row.locked_by ? `<div class="srownote">🔒 ${escHtml(tr("locked at the weapon's default by"))} ${escHtml(panelSourceLabel(row.locked_by))}</div>` : ""}
      ${bucketLine(row)}
      ${(row.sources || []).map(srcLine).join("")}
    </div>`;
  const dmgHtml = (p) => (p.damage && p.damage.length)
    ? `<div class="sdmg-title">${tr("Damage (combined)")} — ${p.damage_total} ${tr("total")}</div>` +
      p.damage.map((d) => `<div class="sdmg"><span class="sk">${DT(d.type)}</span><span class="sv"><b>${d.amount}</b> <span class="snote">${d.share}</span></span></div>`).join("")
    : "";
  // A weapon is the GUN plus the PROJECTILE(s) it launches: the gun block
  // carries cadence and capacity, each projectile block its own damage,
  // crit and status — and a radial its blast geometry too. An Incarnon
  // Laetum shot is two instances, so it renders two projectile blocks.
  const partHtml = (p) => `
    <div class="fpart" data-part="${p.id}">
      <div class="fparth">${tr(p.label)}<span class="fmeta">${tr(p.meta)}</span></div>
      ${(p.stats || []).map(rowHtml).join("")}
      ${dmgHtml(p)}
    </div>`;
  const traitsHtml = (list) => (list && list.length)
    ? `<div class="ftraits"><div class="ftraitsh">◆ ${escHtml(tr("Weapon Traits"))}</div>${list.map(rowHtml).join("")}</div>`
    : "";
  // EVERY available form renders as its own section (base + Incarnon side
  // by side — no switching), headed by the form name + trigger mechanics.
  // Indirect stats (recoil, accuracy, ammo…) render like any bucket — they
  // are outside theoretical DPS but real in practice, so the panel states them.
  const section = (f) => `
    <div class="fsec">
      <div class="fhead">${tr(f.label)}<span class="fmeta">${f.meta}</span></div>
      ${traitsHtml(f.traits)}
      ${[...(f.stats || []), ...(f.elements || []), ...(f.indirect || [])].map(rowHtml).join("")}
      ${(f.parts || []).map(partHtml).join("")}
    </div>`;
  $("stats-rows").innerHTML = (r.forms || []).map(section).join("");
  $("stats-damage").innerHTML = "";

  // WHO IS HOLDING THE GUN, stated before the clauses that read it. Several perks and mods are answered by the PLAYER — a gate at
  // 200 max energy, a bonus per 75 health, Primary Bulwark past 1,000 armor —
  // and the panel listed those clauses while saying nothing about the numbers
  // deciding them. The fields above read "0 = no frame", which is what they
  // MEAN and not what the fight resolved to once a frame, an aura or an archon
  // shard had moved them.
  //
  // The numbers are the SERVER's, from the same `tenno_from` every gate is
  // asked against, so this cannot drift from what was actually simulated.
  const wf = r.tenno;
  // THE WIELDER BEFORE THE OVERRIDES moves the fight panel's floor line and the
  // number a ticked override starts at, so a new one redraws the fight panel.
  const wielderNow = r.wielder || null;
  if (JSON.stringify(wielderNow) !== JSON.stringify(panelWielder)) {
    panelWielder = wielderNow;
    if (typeof renderSim === "function") renderSim();
  }
  $("stats-conditionals").innerHTML = (wf
    ? `<div class="sdmg-title">${escHtml(tr("Who is holding it"))}${wielderNow ? " · " + escHtml(tr(wielderNow.name)) : ""}</div>` +
      // ITS OWN CLASS, not `.scond`: that class IS the list of conditional
      // clauses, and `#stats-conditionals .scond` is how they are counted.
      `<div class="swielder">` + [
        [tr("Health"), wf.health], [tr("Shield"), wf.shield], [tr("Armor"), wf.armor],
        [tr("Max energy"), wf.energy], [tr("Sprint"), wf.sprint],
      ].map(([l, v]) => `<span><b>${escHtml(l)}</b> ${sig2(v || 0)}</span>`).join("")
      + `</div>`
    : "") + ((r.conditionals && r.conditionals.length)
    ? `<div class="sdmg-title">Conditional / not merged</div>` +
      r.conditionals.map((c) => `<div class="scond ${c.active ? "" : "off"}"><b>${escHtml(panelSourceLabel(c.mod))}</b>: ${c.desc} <span class="snote">${escHtml(tr(c.why))}</span></div>`).join("")
    : "");
  // The build's configurable buffs (weapon-scoped) drive the Sim section 2.
  buffList = r.buffs || [];
  renderSimBuffs();
}

// Wiki page for an item, from its display name (the data files' source
// urls follow the same Name_With_Underscores convention).
const wikiUrl = (name) => "https://wiki.warframe.com/w/" + encodeURIComponent(name.replace(/ /g, "_"));
// EVERY item name (mod / arcane / evolution) opens its wiki page in a new
// tab; the click never triggers the card's own handlers.
// ALWAYS pass an explicit url built from the ENGLISH name (x.name_en ||
// x.name) — `text` is the displayed (possibly localized) name, and the
// wiki only has English page names. The no-url fallback exists for plain
// English literals only.
const wl = (text, url) => `<a class="wl" href="${url || wikiUrl(text)}" target="_blank" rel="noopener" onclick="event.stopPropagation()">${text}</a>`;

/// THE WIKI PAGE BEHIND A MOD CARD — and a RIVEN'S IS THE MECHANIC'S.
///
/// Every other mod is one published card with one page. A riven is generated:
/// "Argon Critacan" is a name a drop invented, the wiki has no page by it, and
/// building the URL from the name the way the rest do gives a link that always
/// 404s. What a reader clicking a riven wants is the mechanic — rolling,
/// the stat pools — which is `Riven Mods`.
const modWikiUrl = (m) => (m.riven ? wikiUrl("Riven Mods") : wikiUrl(m.name_en || m.name));

/// THE ONE NUMBER THIS APP DOES NOT COMPUTE — what a card costs to buy.
///
/// warframe.market is the authority there and we are not competing with it, so
/// a tradeable card carries a mark that opens its page. The slug comes from
/// `/api/meta` (`engine::data::market`), never from the display name: a name
/// join pairs "Blaze" the mod with "Blaze" the arcane, and a localized page
/// has no English name to join on at all.
///
/// NO PRICE IS FETCHED. A price needs a refresh rule and a staleness rule, and
/// the app would then hold a number it cannot stand behind next to numbers it
/// can.
const MARKET = "https://warframe.market";
const marketItemUrl = (slug) => `${MARKET}/items/${encodeURIComponent(slug)}`;

/// THE AUCTION SEARCH FOR A RIVEN — filtered to the stats it actually rolled.
///
/// Not the weapon's whole auction list: unfiltered, that page returns its own
/// 500-result ceiling sorted by nothing a holder cares about. Naming the
/// stats turns it into the rivens that COMPETE with the one on screen, which
/// is the comparison the card's own number was asking for.
///
/// A stat we cannot translate is not silently dropped — see `rivenMarketUrl`.
const marketAuctionUrl = (weaponSlug, positives, negatives) => {
  const q = [["type", "riven"], ["weapon_url_name", weaponSlug]];
  if (positives.length) q.push(["positive_stats", positives.join(",")]);
  if (negatives.length) q.push(["negative_stats", negatives.join(",")]);
  return `${MARKET}/auctions/search?` +
    q.map(([k, v]) => `${k}=${encodeURIComponent(v)}`).join("&");
};

/// The auction link for one riven card, or null if it cannot be built HONESTLY.
///
/// A missing stat slug would produce a NARROWER search than the riven —
/// different rivens, presented as the comparable ones — so a stat that does
/// not translate cancels the link rather than shrinking the query.
function rivenMarketUrl(spec, weapon) {
  const slug = (weapon || {}).market_riven_slug;
  if (!slug || !spec) return null;
  const table = META.market_riven_stats || {};
  // An UNFILLED slot is a card still being described, not a stat that failed
  // to translate — it narrows nothing, so it is skipped and the rest still
  // search.
  const named = (xs) => xs.filter((s) => s && s.id).map((s) => table[s.id]);
  const pos = named(spec.bonuses || []), neg = named(spec.malus ? [spec.malus] : []);
  if (!pos.length || pos.concat(neg).some((s) => !s)) return null;
  return marketAuctionUrl(slug, pos, neg);
}

/// The mark itself. `marketPrefs.on` is the reader's switch (topbar ⋯), and
/// the link is skipped entirely when it is off — not hidden with CSS, so the
/// page does not ship a row of dead anchors to a reader who said no.
const marketLink = (url, title) => (!url || marketPrefs.on === false ? "" :
  `<a class="wm" href="${url}" target="_blank" rel="noopener" title="${escHtml(title)}"
      onclick="event.stopPropagation()" aria-label="${escHtml(title)}"><svg viewBox="0 0 24 24" width="12" height="12"
      aria-hidden="true" focusable="false"><path fill="currentColor" d="M7 4h10a1 1 0 0 1 .97.76l2 8A1 1 0 0 1 19 14H5a1 1 0 0 1-.97-1.24l2-8A1 1 0 0 1 7 4zm0 12h10a1 1 0 0 1 0 2H7a1 1 0 0 1 0-2zm1.5 3a1.5 1.5 0 1 1 0 3 1.5 1.5 0 0 1 0-3zm7 0a1.5 1.5 0 1 1 0 3 1.5 1.5 0 0 1 0-3z"/></svg></a>`);

/// THE MARK ON A MOD CARD, wherever a card is drawn: the builder's picker and
/// the optimizer's scope (both through `modRow`) and the EQUIPPED slot, which
/// is where a reader decides they want one and is the arcane slot's own rule.
///
/// A RIVEN'S MARK IS ITS AUCTION, not an item page: warframe.market has no
/// item to sell for "Argon Critacan", and the same generated-name problem that
/// sends a riven's wiki link to `Riven Mods` sends its price question to the
/// auctions for the weapon it is on, filtered to the stats it rolled.
const modMarketLink = (m) => marketLink(
  m.riven ? m.market_url : (m.market_slug && marketItemUrl(m.market_slug)),
  tr(m.riven ? "find rivens with these stats on warframe.market"
    : "price on warframe.market")) + (m.riven ? rivenEditButton(m.id) + rivenAnalysisLink(m.id) : "");

/// THE MARK ON AN ARCANE CARD. Three lists draw an arcane — the equipped slot,
/// the picker and the optimizer's scope — and they are three copies of the
/// same markup rather than one `modRow`, so this is called three times.
const arcaneMarketLink = (a) =>
  marketLink(a.market_slug && marketItemUrl(a.market_slug), tr("price on warframe.market"));

/// THE MARK ON THE WEAPON ITSELF, and the weapon is SOLD or AUCTIONED.
///
/// An ordinary weapon that trades at all trades as an item — a Prime as its
/// SET, which is what the slug names. An adversary weapon has no item: the
/// VALENCE a copy rolled is part of what changes hands, so it is auctioned
/// like a riven, and the link carries the element this build is using. Without
/// that the link lands on every Kuva Bramma ever listed, which is the 500-row
/// ceiling again and not the weapon the reader has configured.
///
/// OUR ELEMENT IDS ARE THEIR FILTER VALUES, all seven checked against the live
/// search: impact, heat, cold, electricity, toxin, magnetic, radiation. It
/// rejects a value it does not know with a 400, and it rejects "electric" —
/// so this is a join and not a coincidence of spelling.
function weaponMarketLink(w) {
  if (!w) return "";
  const auction = w.market_auction;
  if (auction) {
    const el = (valenceSpec(w.id) && valence && valence.element) || "";
    return marketLink(
      `${MARKET}/auctions/search?type=${encodeURIComponent(auction.type)}` +
      `&weapon_url_name=${encodeURIComponent(auction.slug)}` +
      (el ? `&element=${encodeURIComponent(el)}` : ""),
      tr("find this weapon on warframe.market"));
  }
  return marketLink(w.market_slug && marketItemUrl(w.market_slug),
    tr("price on warframe.market"));
}

/// ON BY DEFAULT: the mark is a convenience a reader cannot ask for if they
/// never see it, and it costs one glyph beside a name.
let marketPrefs = { on: true };
try { const s = JSON.parse(localStorage.getItem("wfsim-market")); if (s) marketPrefs = { ...marketPrefs, ...s }; } catch (_) { /* private mode */ }

/// The switch, in the topbar's overflow beside the other page-wide settings.
/// EVERY LIST IS REDRAWN, not just the open one: the mark sits in the picker,
/// in the optimizer's scope and on the equipped slots, and a switch that only
/// reached whichever was on screen would read as broken on the next tab.
(function () {
  const box = $("market-on");
  if (!box) return;
  box.checked = marketPrefs.on !== false;
  box.addEventListener("change", (e) => {
    e.stopPropagation();
    marketPrefs = { ...marketPrefs, on: box.checked };
    try { localStorage.setItem("wfsim-market", JSON.stringify(marketPrefs)); } catch (_) { /* private mode */ }
    if ($("mod-slots")) { renderMods(); renderArcanes(); }
    // The weapon's own mark lives in the title, which nothing above redraws.
    const w = weaponInfo($("weapon") && $("weapon").value);
    if (w) renderWeaponName();
    const pop = $("mod-popover");
    if (pop && !pop.hidden) renderMenu(pickerSlot, $("mod-search").value);
  });
})();

// Description lines at a rank: the verbatim in-game text with the
// rank-varying numbers filled server-side (mods and arcanes alike). Null
// when the pool has no yaml description (hardcoded rifle pool) — callers
// fall back to the model's effect lines.
const descAt = (o, r) => o.desc_ranks
  ? o.desc_ranks[Math.max(0, Math.min(o.desc_ranks.length - 1, r))].split("\n")
  : null;

// The SAME card, in DE's own words, when the active locale has them
// (data/i18n/<locale>/descriptions.yaml — mods and arcanes, one entry per
// rank). Preferred over translating our English line, because a card is not
// a bag of terms: "(x2 for Bows)" is "（弓类武器效果加倍）", which no phrase
// table reaches. Ids never collide across the two tables (engine test).
const officialDesc = (o, r) => {
  if (!I18N || !o || !o.id) return null;
  const t = (I18N.mod_descriptions || {})[o.id] || (I18N.arcane_descriptions || {})[o.id];
  return t && t.length ? t[Math.max(0, Math.min(t.length - 1, r))].split("\n") : null;
};

// Card lines at a rank, ALREADY in the display language: DE's sentence when
// there is one, otherwise our English line with the phrase table applied.
// Every caller renders these verbatim — nothing runs `tf` over a line that
// was already written in the target language.
// An EVOLUTION's card lines. Same rule as a mod's, with one difference that
// matters: when the locale has no transcription, the English falls through
// UNTOUCHED. Running the phrase table over prose is what produced
// "Increase Base 伤害 by +60." — half-swapped is worse than either language,
// and evolutions are the only card written as prose rather than as terms.
// `o.effects` (our own model statement) IS term-shaped, so it still gets tf.
const evoLines = (o) => {
  const zh = I18N && (I18N.evolution_descriptions || {})[o.id];
  if (zh) return zh.split("\n");
  if (o.desc && o.desc.length) return o.desc;      // English, as written
  return (o.effects || []).map(tf);
};

// WHAT WE DO NOT MODEL, appended to whatever the card already says.
//
// Not a replacement: DE's own text is what makes a player expect the thing to
// work, so hiding our gap behind it is the worst of both. `cardLines` prefers
// `officialDesc`, which every one of these has — so a "not modeled" line the
// model produced is suppressed on precisely the items that need it, which is
// how 5 arcanes and 12 mods carried a knowingly skipped effect in silence.
// TWO DIFFERENT ADMISSIONS, and saying "not modelled" for both is what made the
// whole app look unfinished. One is a todo; the other is the edge
// of what a single-target damage simulator IS.
/// AN EVOLUTION'S THREE ADMISSIONS, as chips. A player deciding what to equip
/// needs to know which they are looking at: a todo may be gone next week, an
/// EDGE is what a single-target damage simulator is.
///
/// AND THE THIRD IS NOT A SHORTFALL AT ALL: a clause the GAME does not pay out
/// (M49). It is the chip whose reader ACTION differs most — the other two say
/// wait for us, this one says do not pick the perk for that half, because
/// nobody is going to implement what DE has not shipped.
const evoGapChips = (o, tag) => {
  const todo = o.unmodeled || [];
  const edge = o.out_of_scope || [];
  const dead = o.live_bugs || [];
  const out = [];
  if (todo.length) {
    out.push(`<${tag} class="exchip unmod" title="${escHtml(
      (o.fully_unmodeled && !edge.length
        ? tr("this perk does nothing in the simulation — the model has no rule for it yet")
        : tr("part of this perk is not modelled — what it does here is less than the card says")
      ) + ": " + todo.join(", "))}">${
      escHtml(o.fully_unmodeled && !edge.length ? tr("not modelled yet") : tr("partly modelled"))}</${tag}>`);
  }
  if (edge.length) {
    out.push(`<${tag} class="exchip scope" title="${escHtml(
      tr("this cannot pay out in a one-target fight — it is an edge of the model, not a gap in it")
      + ": " + edge.map((x) => tr(x)).join(" · "))}">${escHtml(tr("nothing to earn here"))}</${tag}>`);
  }
  if (dead.length) {
    out.push(`<${tag} class="exchip livebug" title="${escHtml(
      tr("the card states this and the game does not do it — measured, and the simulation matches the game rather than the card")
      + ": " + dead.map((x) => tr(x)).join(" · "))}">${escHtml(tr("does not work in game"))}</${tag}>`);
  }
  // A FIFTH CHIP, and the second that is not a shortfall of ours — the OPPOSITE
  // advice to the one above it. A live bug says the card is right and the game
  // is broken, so do not pick the perk; a MISPRINT says the effect works and
  // the card is wrong ABOUT it, so pick it for a reason the card does not
  // state. Owner, 2026-08-18: anything that differs from what the game displays
  // is to be noted, and a note nobody can see on the card is not one.
  const wrong = o.misprints || [];
  if (wrong.length) {
    out.push(`<${tag} class="exchip misprint" title="${escHtml(
      tr("this works, and its own card describes it wrongly — the simulation follows the game")
      + ": " + wrong.map((x) => tr(x)).join(" · "))}">${escHtml(tr("card is wrong"))}</${tag}>`);
  }
  return out.length ? " " + out.join(" ") : "";
};

const notModeledLines = (o) => {
  const out = [];
  if (o.not_modeled) {
    out.push(`<span class="unmodeled" title="${escHtml(
      tr("real damage the simulator does not compute yet"),
    )}">⊘ ${escHtml(tr("not modelled yet"))}</span>`);
  }
  // PARTLY modelled: the mod works, and one named effect on it does not. A
  // third line rather than a third flag, because "not modelled yet" over a card
  // that lands 1,000 damage a blast is as wrong as saying nothing.
  const partial = o.unmodeled_effects || [];
  if (partial.length && !o.not_modeled) {
    out.push(`<span class="unmodeled part" title="${escHtml(
      // Each line TRANSLATED, not the label only. An arcane's are short derived
      // tokens with no zh entry and `tr` hands those straight back, so this
      // costs them nothing — but an ABILITY writes whole sentences here, and
      // one of them went out raw the first time (the same way the disclosure
      // banner's paragraph did).
      tr("everything else on this card is modelled; this is not:") + " " +
        partial.map((x) => tr(x)).join(", "),
    )}">⊘ ${escHtml(tr("partly modelled"))}</span>`);
  }
  if (o.out_of_scope) {
    out.push(`<span class="unmodeled oos" title="${escHtml(
      tr("this acts on something a weapon-damage simulator has none of — Warframe energy, enemy behaviour, movement — so it would change no number here"),
    )}">◇ ${escHtml(tr("outside the sim"))}</span>`);
  }
  // A FOURTH ADMISSION, and the only one that is not a shortfall: this IS
  // modelled, it matches the live game, and DE did not mean it to work this way. The other three say the number is lower than the
  // card; this one says the number is right today and a hotfix takes it away,
  // which is a different thing for a player to know before building around
  // it.
  for (const why of o.live_bugs || []) {
    out.push(`<span class="livebug" title="${escHtml(
      tr("this matches the live game and is a bug — DE may patch it, and the number here changes when they do") + ": " + tr(why),
    )}">⚑ ${escHtml(tr("unintended, modelled as it plays"))}</span>`);
  }
  return out;
};

const cardLines = (o, r, fallback) =>
  (officialDesc(o, r) || (descAt(o, r) || fallback || o.effects || []).map(tf))
    .concat(notModeledLines(o));

// One slot card (regular or exilus) with its polarity / rank / menu wiring.
function buildSlot(i) {
  // AN INDEX WITH NO ENTRY IS AN EMPTY SLOT, and this has to be total over the
  // nine of them. `slots` starts empty and is filled while a weapon is applied,
  // so anything that redraws the build during that window — the riven names
  // arriving, say — asked for a slot that did not exist yet and took the whole
  // page down with it, at boot, for everyone.
  const s = slots[i] || {};
  const el = document.createElement("div");
  const m = s.mod ? modById(s.mod) : null;
  // THE SLOT'S NUMBER, because the picker already speaks it and the grid did
  // not answer. A placed mod's chip in the picker reads "slot 5", and the eight
  // slots are drawn two to a row — so nothing on screen said whether 5 was the
  // third row's left cell or the first column's fifth (player report via the
  // owner, 2026-08-10).
  //
  // It is not decoration: the same mod is worth something different in another
  // slot, because ELEMENTS COMBINE IN SLOT ORDER. A player rearranging for
  // Corrosive instead of Radiation is reading exactly this number.
  //
  // The exilus slot is left unnumbered: there is one of it, its block is
  // labelled, and the picker calls it "exilus" rather than a number.
  if (m) {
    el.className = "slot filled" + (m.rarity ? " rar-" + m.rarity : "");
    const r = m.riven ? m.riven_rank : s.rank == null ? m.max_rank : s.rank;
    const base = modDrain(m, r);
    const eff = slotDrain(base, m.polarity, s.pol);
    const lowered = r < m.max_rank;
    const maxOnly = !m.riven && m.lower_ranks_unmodelled;
    const rank = m.max_rank > 0
      ? `<span class="rank ${lowered ? "lowered" : ""}">${maxOnly ? "" : '<button class="rk" data-d="-1">−</button>'}<b>R${r}${lowered ? "/" + m.max_rank : ""}</b>${maxOnly ? "" : '<button class="rk" data-d="1">+</button>'}</span>`
      : "";
    // The configured mod shows its CURRENT description (values at the
    // slot's rank), exactly like the in-game card.
    //
    // ASKED THE WAY THE PICKER ASKS IT. This required a `desc_ranks` or an
    // official description, which a RIVEN has neither of — its card text is its
    // rolled stats, printed by the engine and carried on `effects`. So the same
    // riven listed its lines in the picker and lost them the moment it was
    // equipped, which is the one place a player reads them while building.
    // `cardLines` already falls back to `effects`; the gate was the only thing
    // in the way, and dropping it makes the slot agree with the list it came
    // from rather than adding a second rule about what a card may say.
    const desc = cardLines(m, r);
    // WHAT THE SLOT'S COLOUR DID TO THIS MOD, said the way the arsenal says it:
    // the mod's OWN polarity next to the number, and the number coloured for
    // the three answers — matched halves it, a different colour adds 25%, an
    // unpolarized slot is neither. The card carried the SLOT's colour and not
    // the mod's, so there was nothing on screen to compare it against and a
    // +25% surcharge read as an ordinary drain.
    const matchedPol = s.pol === m.polarity || (s.pol === "Omni" && m.polarity !== "Umbra");
    const fit = !s.pol ? "" : matchedPol ? " matched" : " mismatched";
    el.innerHTML = polBtn(s.pol, i) + imgTag(IMG(m.image), "mod") +
      `<div class="info"><div class="mn">${wl(m.name, modWikiUrl(m))}${modMarketLink(m)}</div>${desc.length ? `<div class="me">${desc.map((x) => `<div>${x}</div>`).join("")}</div>` : ""}<div class="drow"><div class="dr${fit}"><span class="mpol" title="${escHtml(polCap(m.polarity))}">${polGlyph(m.polarity)}</span>${eff} drain${eff !== base ? ` (base ${base})` : ""}</div>${rank}</div></div>` +
      `<button class="dots" title="options">⋯</button>`;
    el.querySelector(".dots").addEventListener("click", (e) => { e.stopPropagation(); openModSlotMenu(i, e.currentTarget); });
    el.querySelectorAll(".rk").forEach((b) => b.addEventListener("click", (e) => {
      e.stopPropagation();
      const nr = Math.max(0, Math.min(m.max_rank, r + Number(b.dataset.d)));
      if (m.riven) { setRivenRank(m.id, nr); return; }
      equipMod(i, slots[i].mod, nr); renderMods();
    }));
  } else {
    const away = absentAt(BUILDS, activePreset, ["slots", i, "mod"]);
    el.className = "slot empty" + (away ? " absent" : "");
    el.innerHTML = polBtn(s.pol, i) + (away
      ? `<span class="plus">${escHtml(isRivenId(away.ref) ? tr("riven not on this browser") : tr("Unavailable mod: {id}").replace("{id}", away.ref))}</span>`
      : `<span class="plus">${i === EXILUS ? "+ add exilus mod" : "+ add mod"}</span>`);
    // the WHOLE empty slot opens the picker (the pol-btn stops propagation)
    el.addEventListener("click", (e) => { e.stopPropagation(); openPicker(i, el); });
  }
  // …AND NEITHER IS THE STANCE SLOT, for the same reason the exilus one is
  // unnumbered: there is one of it, its block is labelled, and the picker calls
  // it "stance" rather than a number. Numbered, it read as a tenth main slot.
  if (i !== EXILUS && i !== STANCE) {
    const no = document.createElement("span");
    no.className = "slotno";
    no.textContent = String(i + 1);
    // The same words the picker's chip uses, so the two are findable as one
    // thing rather than as a number and a coincidence.
    no.title = tr("slot") + " " + (i + 1);
    el.appendChild(no);
  }
  // A FIXED STANCE HAS NO MENU AND NO POLARITY TO CHANGE: it cannot be removed
  // and its slot takes no Forma (MEASUREMENTS M94).
  if (i === STANCE && fixedStanceOf($("weapon").value)) {
    const dots = el.querySelector(".dots");
    if (dots) dots.remove();
    el.classList.add("fixed");
    el.title = tr("fixed on this weapon — it cannot be removed, and its slot takes no Forma");
    return el;
  }
  // polarity is decoupled: clickable on every slot (mod or empty, incl. innate)
  el.querySelector(".pol-btn").addEventListener("click", (e) => { e.stopPropagation(); openPolMenu(i); });
  return el;
}

// The DOM node for slot i (popover anchoring).
const slotEl = (i) =>
  i === EXILUS ? $("exilus").firstElementChild
  : i === STANCE ? $("stance").firstElementChild
  : $("mod-slots").children[i];

// ---- Unified modelling scope & remaining unmodelled register (/scope) ----

let scopeFilter = "all";
let scopeQuery = "";
let scopeShowAll = false;

const SCOPE_BOUNDARIES = [
  ["Stealth, noise & awareness", "Targets start alert at 0 s; stealth multipliers and weapon noise ratings do not alter combat numbers."],
  ["Self-stagger, ragdoll, cover & incoming hits", "Targets hold formation without firing back unless a target entry declares a dispel or aura; knockdowns, ragdolls, cover and blocking counters do not change uptime."],
  ["Single active weapon & holster", "Each run scores one weapon without swapping mid-fight; holstered reload and swap buffs stay off unless driven by a weapon play mode."],
  ["Ground Arch-Gun cooldown", "Heavy weapon redeploy cooldowns after exhausting reserves sit outside single-weapon runs; ammo pools follow the scenario's ammo rule."],
  ["Melee, slam & modular tables", "Stance combos use calibrated cycle averages; uncalibrated slam shockwaves or modular part combinations remain disclosed on the affected items."],
  ["Companion cadence", "Companion weapons fire continuously at the scenario target ceiling without AI target-switching, revival pauses or range breaks."],
];

function collectScopeData() {
  const m = META || {};
  const weapons = m.weapons || [];
  const rows = [];
  let wClean = 0;
  for (const w of weapons) {
    const gaps = [...new Set(gapsOf(w).map(trGap))];
    if (w.passive_unmodeled) gaps.unshift(tr("this weapon's passive is not modelled yet"));
    const bugs = (w.live_bugs || []).map(tr);
    if (!gaps.length) wClean++;
    const nonCombat = (w.non_combat || []).map(tr);
    if (gaps.length || bugs.length || nonCombat.length) {
      rows.push({
        cat: "weapons",
        badge: tr("Weapon"),
        name: weaponEntryName(w),
        search: `${w.name || ""} ${w.name_en || ""} ${w.id || ""}`.toLowerCase(),
        href: `${weaponPath(w.id)}/builder`,
        external: false,
        kind: gaps.length ? "todo" : (bugs.length ? "bug" : "scope"),
        lines: [...gaps, ...bugs.map((b) => `⚠ ${b}`), ...nonCombat],
      });
    }
  }

  const seenMods = new Map();
  for (const pool of Object.values(m.mod_pools || {})) {
    for (const mod of pool || []) {
      if (!seenMods.has(mod.id)) seenMods.set(mod.id, mod);
    }
  }
  let mClean = 0;
  for (const mod of seenMods.values()) {
    const u = (mod.unmodeled_effects || []).map(tr);
    if (!mod.not_modeled && !u.length) { mClean++; continue; }
    const lines = u.length ? u : [tr("this mod's combat effect is not modelled yet")];
    rows.push({
      cat: "mods",
      badge: "MOD",
      name: mod.name || mod.id,
      search: `${mod.name || ""} ${mod.name_en || ""} ${mod.id || ""}`.toLowerCase(),
      href: wikiUrl(mod.name_en || mod.name || mod.id),
      external: true,
      kind: "todo",
      lines,
    });
  }

  const arcanes = m.arcanes || [];
  let aClean = 0;
  for (const a of arcanes) {
    const u = (a.unmodeled_effects || []).map(tr);
    if (!a.not_modeled && !u.length) { aClean++; continue; }
    const lines = u.length ? u : [tr("this arcane's combat effect is not modelled yet")];
    rows.push({
      cat: "arcanes",
      badge: tr("Arcane"),
      name: a.name || a.id,
      search: `${a.name || ""} ${a.name_en || ""} ${a.id || ""}`.toLowerCase(),
      href: wikiUrl(a.name_en || a.name || a.id),
      external: true,
      kind: "todo",
      lines,
    });
  }

  let eTotal = 0, eClean = 0;
  for (const w of weapons) {
    for (const tier of w.evolutions || []) {
      for (const o of tier.options || []) {
        eTotal++;
        const u = (o.unmodeled || []).map(tr);
        const oos = (o.out_of_scope || []).map((x) => tr(typeof x === "string" ? x : (x.text || x.clause || "")));
        const bugs = (o.live_bugs || []).map(tr);
        const isTodo = u.length > 0 || (o.fully_unmodeled && !oos.length);
        if (!isTodo) eClean++;
        if (isTodo || oos.length || bugs.length) {
          const lines = [
            ...u,
            ...(isTodo && !u.length ? [tr("this perk is not modelled yet")] : []),
            ...oos,
            ...bugs.map((b) => `⚠ ${b}`),
          ].filter(Boolean);
          rows.push({
            cat: "evolutions",
            badge: tr("Incarnon"),
            name: `${weaponEntryName(w)} · ${o.name || o.id}`,
            search: `${w.name || ""} ${w.name_en || ""} ${o.name || ""} ${o.name_en || ""}`.toLowerCase(),
            href: `${weaponPath(w.id)}/builder`,
            external: false,
            kind: isTodo ? "todo" : (bugs.length ? "bug" : "scope"),
            lines,
          });
        }
      }
    }
  }

  for (const e of m.enemies || []) {
    const u = (e.unmodeled || []).map(tr);
    if (!u.length) continue;
    rows.push({
      cat: "targets",
      badge: tr("Targets"),
      name: e.name || e.id,
      search: `${e.name || ""} ${e.name_en || ""} ${e.id || ""}`.toLowerCase(),
      href: wikiUrl(e.name_en || e.name || e.id),
      external: true,
      kind: "todo",
      lines: u,
    });
  }
  for (const ab of m.abilities || []) {
    const u = (ab.unmodeled_effects || []).map(tr);
    const b = (ab.live_bugs || []).map(tr);
    if (!u.length && !b.length) continue;
    rows.push({
      cat: "targets",
      badge: tr("Ability"),
      name: ab.name || ab.id,
      search: `${ab.name || ""} ${ab.frame || ""} ${ab.id || ""}`.toLowerCase(),
      href: ab.url || wikiUrl(ab.name || ab.id),
      external: true,
      kind: u.length ? "todo" : "bug",
      lines: [...u, ...b.map((x) => `⚠ ${x}`)],
    });
  }
  for (const wf of m.warframes || []) {
    if (!wf.weapon_passive_unmodelled) continue;
    rows.push({
      cat: "targets",
      badge: tr("Warframe"),
      name: wf.name || wf.id,
      search: `${wf.name || ""} ${wf.id || ""}`.toLowerCase(),
      href: `/warframes/${encodeURIComponent(wf.id)}/builder`,
      external: false,
      kind: "todo",
      lines: [tr(wf.weapon_passive_unmodelled)],
    });
  }

  return {
    stats: [
      { label: tr("Weapons"), clean: wClean, total: weapons.length },
      { label: "MOD", clean: mClean, total: seenMods.size },
      { label: tr("Arcanes"), clean: aClean, total: arcanes.length },
      { label: tr("Incarnon perks"), clean: eClean, total: eTotal },
    ],
    rows,
  };
}

function renderScopeList(host, data) {
  if (!host) return;
  const q = scopeQuery.trim().toLowerCase();
  const matched = data.rows.filter((r) =>
    (scopeFilter === "all" || r.cat === scopeFilter)
    && (!q || r.search.includes(q) || r.lines.some((l) => l.toLowerCase().includes(q)))
  );
  const limit = (!q && scopeFilter === "all" && !scopeShowAll) ? 120 : matched.length;
  const shown = matched.slice(0, limit);
  const kindLabel = {
    todo: tr("Not modelled yet"),
    bug: tr("Live game bug"),
    scope: tr("Simulation boundary"),
  };
  host.innerHTML = matched.length
    ? shown.map((r) => `<div class="scope-row">
        <div class="scope-row-head">
          <span class="scope-badge">${escHtml(r.badge)}</span>
          <a class="scope-link" href="${escHtml(r.href)}"${r.external ? ' target="_blank" rel="noopener"' : ""}>${escHtml(r.name)}</a>
          <span class="scope-pill ${escHtml(r.kind)}">${escHtml(kindLabel[r.kind] || "")}</span>
        </div>
        <div class="scope-lines">${r.lines.map((l) => `<div class="scope-line">${escHtml(l)}</div>`).join("")}</div>
      </div>`).join("")
      + (matched.length > limit
        ? `<div class="scope-more"><button class="ghost-btn" id="scope-show-all">${escHtml(tr("Show all ({n})").replace("{n}", String(matched.length)))}</button></div>`
        : "")
    : `<div class="scope-empty">${escHtml(tr("No matching unmodelled items."))}</div>`;
  const moreBtn = $("scope-show-all");
  if (moreBtn) {
    moreBtn.addEventListener("click", () => {
      scopeShowAll = true;
      renderScopeList(host, data);
    });
  }
}

function modellingScopePage(main) {
  const data = collectScopeData();
  const counts = { all: data.rows.length, weapons: 0, mods: 0, arcanes: 0, evolutions: 0, targets: 0 };
  for (const r of data.rows) counts[r.cat] = (counts[r.cat] || 0) + 1;
  const pct = (c, t) => t ? ((c * 100) / t).toFixed(1) : "100.0";
  const tabs = [
    ["all", tr("All")],
    ["weapons", tr("Weapons")],
    ["mods", "MOD"],
    ["arcanes", tr("Arcanes")],
    ["evolutions", tr("Incarnon perks")],
    ["targets", tr("Targets & abilities")],
  ];

  main.innerHTML = `<div class="settings solo scope-page">
    <div class="settings-head">
      <h1>${escHtml(tr("Modelling scope"))}</h1>
      <p class="auth-sub">${escHtml(tr("Completed mechanics are retired from item warnings. Remaining item-specific gaps are listed live below toward zero, while shared simulation boundaries are stated once here."))}</p>
    </div>
    <div class="scope-stats">
      ${data.stats.map((s) => `<div class="scope-stat">
        <div class="scope-stat-k">${escHtml(s.label)}</div>
        <div class="scope-stat-v"><b>${s.clean}</b><span> / ${s.total}</span></div>
        <div class="scope-stat-sub">${pct(s.clean, s.total)}% ${escHtml(tr("clean"))} · ${s.total - s.clean} ${escHtml(tr("with notes"))}</div>
      </div>`).join("")}
    </div>
    <section class="settings-block">
      <h2>${escHtml(tr("Shared simulation boundaries"))}</h2>
      <div class="scope-bounds">
        ${SCOPE_BOUNDARIES.map(([k, v]) => `<div class="scope-bound"><b>${escHtml(tr(k))}</b><span>${escHtml(tr(v))}</span></div>`).join("")}
      </div>
    </section>
    <section class="settings-block">
      <h2>${escHtml(tr("Remaining item-specific disclosures"))}</h2>
      <div class="scope-toolbar">
        <div class="scope-tabs" id="scope-tabs">
          ${tabs.map(([id, label]) => `<button type="button" class="chip${scopeFilter === id ? " active" : ""}" data-scope-cat="${id}">${escHtml(label)} <span class="snote">${counts[id] || 0}</span></button>`).join("")}
        </div>
        <input id="scope-search" class="scope-search" type="search" value="${escHtml(scopeQuery)}" placeholder="${escHtml(tr("Search weapons, mods, arcanes or mechanics…"))}" />
      </div>
      <div class="scope-list" id="scope-list"></div>
    </section>
  </div>`;

  const listEl = $("scope-list");
  renderScopeList(listEl, data);
  const tabsEl = $("scope-tabs");
  if (tabsEl) {
    tabsEl.addEventListener("click", (e) => {
      const btn = e.target.closest("[data-scope-cat]");
      if (!btn) return;
      scopeFilter = btn.dataset.scopeCat;
      scopeShowAll = false;
      for (const b of tabsEl.querySelectorAll("[data-scope-cat]")) b.classList.toggle("active", b.dataset.scopeCat === scopeFilter);
      renderScopeList(listEl, data);
    });
  }
  const searchEl = $("scope-search");
  if (searchEl) {
    searchEl.addEventListener("input", () => {
      scopeQuery = searchEl.value || "";
      renderScopeList(listEl, data);
    });
  }
}


