import { fmtDec, fmtInt, formatShortDate } from "./calc.js";

export function renderCalorieRing(container, summary) {
  const size = 168;
  const r = 68;
  const c = 2 * Math.PI * r;
  let pct = 0;
  let gradA = "var(--accent)";
  let gradB = "#7dd9c2";
  let bigText = fmtInt(summary.consumed);
  let label = "kcal consommées";
  let sub = "Définis ta dépense";

  if (summary.budget != null && summary.budget > 0) {
    pct = Math.min(1, Math.max(0, summary.consumed / summary.budget));
    if (summary.remaining >= 0) {
      bigText = fmtInt(summary.remaining);
      label = "kcal restantes";
      sub = `Budget ${fmtInt(summary.budget)} kcal`;
      if (pct > 0.92) {
        gradA = "#f49b6c";
        gradB = "#f7c873";
      }
    } else {
      bigText = `+${fmtInt(Math.abs(summary.remaining))}`;
      label = "kcal au-dessus";
      sub = `Budget ${fmtInt(summary.budget)} kcal`;
      gradA = "#e05d6f";
      gradB = "#f49b6c";
    }
  } else if (summary.budget === 0) {
    pct = 1;
    bigText = fmtInt(summary.consumed);
    label = "kcal consommées";
    sub = "Budget dépassé";
    gradA = "#e05d6f";
    gradB = "#f49b6c";
  }

  const offset = c * (1 - pct);
  container.innerHTML = `
    <svg class="ring-svg" viewBox="0 0 ${size} ${size}" aria-hidden="true">
      <defs>
        <linearGradient id="ringGrad" x1="0%" y1="0%" x2="100%" y2="100%">
          <stop offset="0%" stop-color="${gradA}" />
          <stop offset="100%" stop-color="${gradB}" />
        </linearGradient>
      </defs>
      <circle cx="${size / 2}" cy="${size / 2}" r="${r}" fill="none" stroke="var(--surface-2)" stroke-width="14" />
      <circle cx="${size / 2}" cy="${size / 2}" r="${r}" fill="none" stroke="url(#ringGrad)" stroke-width="14"
        stroke-linecap="round" stroke-dasharray="${c.toFixed(1)}" stroke-dashoffset="${offset.toFixed(1)}"
        transform="rotate(-90 ${size / 2} ${size / 2})" style="transition: stroke-dashoffset .5s cubic-bezier(.22,1,.36,1)" />
    </svg>
    <div class="ring-center">
      <span class="ring-num num">${bigText}</span>
      <span class="ring-label">${label}</span>
      <span class="ring-sub">${sub}</span>
    </div>
  `;
}

export function renderCaloriesChart(container, tipEl, days, deficitGoal) {
  const hasAny = days.some((d) => d.entryCount > 0);
  if (!hasAny) {
    container.innerHTML = `<div class="chart-empty">Enregistre des repas pour voir ta courbe de calories ici.</div>`;
    tipEl.textContent = "";
    return;
  }

  const W = 520;
  const H = 190;
  const padL = 38;
  const padR = 10;
  const padT = 14;
  const padB = 28;
  const plotW = W - padL - padR;
  const plotH = H - padT - padB;

  const budgets = days.map((d) => (d.burnedKcal != null ? Math.max(0, d.burnedKcal - deficitGoal) : null));
  const maxVal = Math.max(
    1800,
    ...days.map((d) => d.consumedKcal),
    ...budgets.filter((b) => b != null)
  );
  const yMax = Math.ceil(maxVal / 500) * 500;
  const y = (v) => padT + plotH - (Math.min(yMax, Math.max(0, v)) / yMax) * plotH;

  const barStep = plotW / days.length;
  const barW = Math.max(4, Math.min(28, barStep * 0.62));

  // Grille horizontale
  const ticks = [0, yMax / 2, yMax];
  let grid = ticks
    .map((t) => {
      const yy = y(t).toFixed(1);
      return `<line x1="${padL}" y1="${yy}" x2="${W - padR}" y2="${yy}" stroke="var(--border)" stroke-dasharray="3 3" />
              <text x="${padL - 6}" y="${(+yy + 3.5).toFixed(1)}" text-anchor="end" fill="var(--muted)" font-size="10">${Math.round(t)}</text>`;
    })
    .join("");

  // Ligne budget cible
  const budgetPts = days
    .map((d, i) => {
      const b = budgets[i];
      if (b == null) return null;
      const cx = padL + i * barStep + barStep / 2;
      return `${cx.toFixed(1)},${y(b).toFixed(1)}`;
    })
    .filter(Boolean);
  const budgetLine =
    budgetPts.length >= 2
      ? `<polyline points="${budgetPts.join(" ")}" fill="none" stroke="var(--muted)" stroke-width="1.6" stroke-dasharray="4 4" opacity="0.7" />`
      : "";

  const labelEvery = days.length > 14 ? 5 : 1;
  const bars = days
    .map((d, i) => {
      const cx = padL + i * barStep + barStep / 2;
      const x = cx - barW / 2;
      const b = budgets[i];
      const over = b != null && d.consumedKcal > b;
      const fill = d.entryCount === 0 ? "var(--surface-2)" : over ? "var(--danger)" : "var(--accent)";
      const h = d.entryCount === 0 ? 4 : Math.max(4, padT + plotH - y(d.consumedKcal));
      const yy = padT + plotH - h;
      const showLbl = i % labelEvery === 0 || i === days.length - 1;
      const lbl = showLbl
        ? `<text x="${cx.toFixed(1)}" y="${H - 8}" text-anchor="middle" fill="var(--muted)" font-size="10">${formatShortDate(d.date).replace(".", "")}</text>`
        : "";
      return `<g class="bar-g" data-idx="${i}" style="cursor:pointer">
        <rect x="${(cx - barStep / 2).toFixed(1)}" y="${padT}" width="${barStep.toFixed(1)}" height="${plotH}" fill="transparent" />
        <rect x="${x.toFixed(1)}" y="${yy.toFixed(1)}" width="${barW.toFixed(1)}" height="${h.toFixed(1)}" rx="4" fill="${fill}" opacity="0.92" />
        ${lbl}
      </g>`;
    })
    .join("");

  container.innerHTML = `<svg class="chart-svg" viewBox="0 0 ${W} ${H}">${grid}${bars}${budgetLine}</svg>`;

  const showTip = (idx) => {
    const d = days[idx];
    if (!d) return;
    const def = d.deficit != null ? ` · Déf. ${d.deficit >= 0 ? "+" : ""}${fmtInt(d.deficit)}` : "";
    tipEl.textContent = `${formatShortDate(d.date)} : ${fmtInt(d.consumedKcal)} kcal${def}`;
  };
  const lastLogged = [...days].reverse().findIndex((d) => d.entryCount > 0);
  if (lastLogged >= 0) showTip(days.length - 1 - lastLogged);

  container.querySelectorAll(".bar-g").forEach((el) => {
    el.addEventListener("pointerenter", () => showTip(Number(el.dataset.idx)));
    el.addEventListener("click", () => showTip(Number(el.dataset.idx)));
  });
}

export function renderWeightChart(container, weights) {
  if (!weights || weights.length === 0) {
    container.innerHTML = `<div class="chart-empty">Enregistre ta première pesée pour suivre ton évolution.</div>`;
    return;
  }
  const W = 520;
  const H = 165;
  const padL = 42;
  const padR = 16;
  const padT = 16;
  const padB = 26;
  const plotW = W - padL - padR;
  const plotH = H - padT - padB;

  const vals = weights.map((w) => w.weightKg);
  const minW = Math.floor(Math.min(...vals) - 1);
  const maxW = Math.ceil(Math.max(...vals) + 1);
  const span = Math.max(2, maxW - minW);

  const x = (i) =>
    weights.length === 1 ? padL + plotW / 2 : padL + (i / (weights.length - 1)) * plotW;
  const y = (v) => padT + plotH - ((v - minW) / span) * plotH;

  const ticks = [minW, minW + span / 2, maxW];
  const grid = ticks
    .map((t) => {
      const yy = y(t).toFixed(1);
      return `<line x1="${padL}" y1="${yy}" x2="${W - padR}" y2="${yy}" stroke="var(--border)" stroke-dasharray="3 3" />
              <text x="${padL - 6}" y="${(+yy + 3.5).toFixed(1)}" text-anchor="end" fill="var(--muted)" font-size="10">${fmtDec(t)}</text>`;
    })
    .join("");

  const pts = weights.map((w, i) => [x(i), y(w.weightKg)]);
  const line =
    pts.length >= 2
      ? `<path d="M ${pts.map(([px, py]) => `${px.toFixed(1)} ${py.toFixed(1)}`).join(" L ")}" fill="none" stroke="var(--accent)" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" />`
      : "";
  const area =
    pts.length >= 2
      ? `<path d="M ${pts[0][0].toFixed(1)} ${(padT + plotH).toFixed(1)} L ${pts.map(([px, py]) => `${px.toFixed(1)} ${py.toFixed(1)}`).join(" L ")} L ${pts[pts.length - 1][0].toFixed(1)} ${(padT + plotH).toFixed(1)} Z" fill="var(--accent)" opacity="0.11" />`
      : "";

  const dots = weights
    .map((w, i) => {
      const [cx, cy] = pts[i];
      const showLbl = i === 0 || i === weights.length - 1 || (weights.length <= 7);
      const lbl = showLbl
        ? `<text x="${cx.toFixed(1)}" y="${H - 6}" text-anchor="middle" fill="var(--muted)" font-size="10">${formatShortDate(w.date).replace(".", "")}</text>`
        : "";
      return `<circle cx="${cx.toFixed(1)}" cy="${cy.toFixed(1)}" r="4.2" fill="var(--surface)" stroke="var(--accent)" stroke-width="2.4">
                <title>${formatShortDate(w.date)} : ${fmtDec(w.weightKg)} kg</title>
              </circle>${lbl}`;
    })
    .join("");

  container.innerHTML = `<svg class="chart-svg" viewBox="0 0 ${W} ${H}">${grid}${area}${line}${dots}</svg>`;
}

export function renderMacroDist(container, trends) {
  const pK = trends.avgProtein * 4;
  const cK = trends.avgCarbs * 4;
  const fK = trends.avgFat * 9;
  const total = pK + cK + fK;
  if (total <= 0) {
    container.innerHTML = `<div class="chart-empty">Pas encore de macros enregistrées sur cette période.</div>`;
    return;
  }
  const pPct = Math.round((pK / total) * 100);
  const cPct = Math.round((cK / total) * 100);
  const fPct = Math.max(0, 100 - pPct - cPct);

  container.innerHTML = `
    <div class="macro-stack-bar">
      <div style="width:${pPct}%;background:var(--p-color)"></div>
      <div style="width:${cPct}%;background:var(--c-color)"></div>
      <div style="width:${fPct}%;background:var(--f-color)"></div>
    </div>
    <div class="macro-legend-row">
      <div class="macro-leg-item">
        <span class="macro-name"><i class="m-dot m-p"></i>Protéines</span>
        <strong class="num">${fmtDec(trends.avgProtein)} g</strong>
        <span class="muted-sm">${pPct}% des kcal</span>
      </div>
      <div class="macro-leg-item">
        <span class="macro-name"><i class="m-dot m-c"></i>Glucides</span>
        <strong class="num">${fmtDec(trends.avgCarbs)} g</strong>
        <span class="muted-sm">${cPct}% des kcal</span>
      </div>
      <div class="macro-leg-item">
        <span class="macro-name"><i class="m-dot m-f"></i>Lipides</span>
        <strong class="num">${fmtDec(trends.avgFat)} g</strong>
        <span class="muted-sm">${fPct}% des kcal</span>
      </div>
    </div>
  `;
}
