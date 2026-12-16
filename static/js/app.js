import { api, cacheGet, cacheSet, flushQueue, setSyncListener, setSyncState } from "./api.js";
import {
  MEALS,
  computeDaySummary,
  computeMacroGoals,
  defaultMeal,
  fmtDec,
  fmtInt,
  formatDayLabel,
  formatShortDate,
  profileBurn,
  shiftIso,
  today,
} from "./calc.js";
import {
  renderCalorieRing,
  renderCaloriesChart,
  renderMacroDist,
  renderWeightChart,
} from "./charts.js";
import { burstConfetti, computeMood, randomBoopQuote, renderBuddySVG } from "./fun.js";

const $ = (sel, root = document) => root.querySelector(sel);
const $$ = (sel, root = document) => [...root.querySelectorAll(sel)];

const state = {
  tab: "day",
  date: today(),
  configured: false,
  connected: false,
  user: null,
  settings: {
    deficitGoal: 700,
    weight: null,
    height: null,
    age: null,
    sex: null,
    activity: 1.2,
    macroMode: "auto",
    proteinGoal: null,
    carbsGoal: null,
    fatGoal: null,
    accent: "#3da682",
    theme: "system",
  },
  day: { date: today(), entries: [], burn: {}, yesterdayMeals: {}, streak: 0 },
  boopCount: 0,
  celebratedProtein: {},
  trendsRange: 7,
  trends: null,
  savedFoods: { favorites: [], recents: [], customFoods: [] },
  // Add sheet state
  addMeal: defaultMeal(),
  addMode: "search",
  selectedFood: null,
  searchAbort: null,
  searchTimer: null,
  // Edit sheet state
  editingEntry: null,
  // Scanner
  scanStream: null,
  scanTimer: null,
  // Google Health fetch throttling
  lastHealthFetch: {},
};

// ---- Toasts ----

function toast(msg, actionLabel = null, onAction = null) {
  const host = $("#toasts");
  const el = document.createElement("div");
  el.className = "toast";
  const span = document.createElement("span");
  span.textContent = msg;
  el.appendChild(span);
  if (actionLabel && onAction) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.textContent = actionLabel;
    btn.onclick = () => {
      onAction();
      el.remove();
    };
    el.appendChild(btn);
  }
  host.appendChild(el);
  setTimeout(() => el.remove(), actionLabel ? 5500 : 3200);
}

// ---- Theme & Accent ----

function isDarkActive(theme) {
  if (theme === "dark") return true;
  if (theme === "light") return false;
  return window.matchMedia?.("(prefers-color-scheme: dark)").matches ?? false;
}

function applyAppearance(settings) {
  const theme = settings.theme || "system";
  if (theme === "light" || theme === "dark") {
    document.documentElement.dataset.theme = theme;
  } else {
    delete document.documentElement.dataset.theme;
  }
  const dark = isDarkActive(theme);
  const icon = $("#theme-quick-icon");
  if (icon) icon.textContent = dark ? "☀️" : "🌙";
  const btn = $("#btn-theme-quick");
  if (btn) btn.title = dark ? "Passer en mode clair" : "Passer en mode sombre";
  const meta = $("#meta-theme-override");
  if (meta) meta.content = dark ? "#13161d" : "#f6faf8";

  if (settings.accent && /^#[0-9a-fA-F]{6}$/.test(settings.accent)) {
    document.documentElement.style.setProperty("--accent", settings.accent);
  }
  try {
    localStorage.setItem("fitfood:v2:prefs", JSON.stringify({ theme, accent: settings.accent }));
  } catch {}
}

// ---- Bootstrap & Sync ----

async function init() {
  if ("serviceWorker" in navigator) {
    navigator.serviceWorker.register("/sw.js").catch(() => {});
  }

  setSyncListener((st, label) => {
    const badge = $("#sync-badge");
    badge.dataset.state = st;
    $("#sync-label").textContent = label;
  });

  // Vérifier message retour OAuth dans l'URL
  const params = new URLSearchParams(location.search);
  const gParam = params.get("google");
  if (gParam) {
    history.replaceState({}, "", "/");
    if (gParam === "ok") toast("Compte Google connecté !");
    else if (gParam === "interdit") showWelcomeError("Ce compte Google n'est pas autorisé sur cette instance.");
    else if (gParam === "refuse") showWelcomeError("Connexion Google annulée.");
    else showWelcomeError("Erreur lors de la connexion Google. Réessaie.");
  }

  bindEvents();

  // Charger depuis cache pour un affichage instantané si déjà connecté
  const cachedSettings = cacheGet("settings");
  if (cachedSettings) {
    state.settings = { ...state.settings, ...cachedSettings };
  }
  applyAppearance(state.settings);

  try {
    const me = await api.me();
    state.configured = !!me.configured;
    state.connected = !!me.connected;
    state.user = me.user;

    if (state.configured && !state.user) {
      $("#welcome-screen").hidden = false;
      $("#app-shell").hidden = true;
      return;
    }

    if (me.settings) {
      state.settings = { ...state.settings, ...me.settings };
      cacheSet("settings", state.settings);
      applyAppearance(state.settings);
    }
    showApp();
  } catch {
    // Hors ligne au démarrage : utiliser le cache si disponible
    const cachedDay = cacheGet("day:" + state.date);
    if (cachedDay || cachedSettings) {
      setSyncState("offline", "Hors ligne");
      showApp(true);
    } else {
      $("#welcome-screen").hidden = false;
      showWelcomeError("Serveur injoignable. Vérifie ta connexion.");
    }
  }
}

function showWelcomeError(msg) {
  const el = $("#welcome-error");
  el.textContent = msg;
  el.hidden = false;
}

async function showApp(offlineBoot = false) {
  $("#welcome-screen").hidden = true;
  $("#app-shell").hidden = false;

  updateAccountUI();
  checkV1Migration();
  renderSettingsForm();

  if (!offlineBoot) {
    await flushQueue();
  }
  await loadDay(state.date, { autoHealth: !offlineBoot });
  loadSavedFoods();
}

function updateAccountUI() {
  const showRefresh = state.configured && state.connected;
  $("#btn-health-refresh").hidden = !showRefresh;
  $("#google-reconnect-banner").hidden = !(state.configured && state.user && !state.connected);
  $("#btn-reconnect-google").hidden = !state.configured;
  $("#btn-logout").hidden = !state.configured;

  if (state.user) {
    const firstName = (state.user.name || "").split(" ")[0];
    const greet = $("#brand-greeting");
    if (firstName) {
      greet.textContent = `Bonjour ${firstName}`;
      greet.hidden = false;
    }
    $("#set-user-name").textContent = state.user.name || state.user.email;
    $("#set-user-email").textContent =
      state.user.email + (state.connected ? " · Google Health actif" : " · Google Health à reconnecter");
    $("#set-avatar").textContent = (state.user.name || state.user.email || "F")[0].toUpperCase();
  } else {
    $("#set-user-name").textContent = "Compte local";
    $("#set-user-email").textContent = "Synchronisé sur ce serveur";
    $("#set-avatar").textContent = "F";
  }
}

// ---- V1 localStorage migration ----

function getV1Data() {
  try {
    if (localStorage.getItem("fitfood:v2:v1imported") === "1") return null;
    const raw = localStorage.getItem("fitfood:v1");
    if (!raw) return null;
    const parsed = JSON.parse(raw);
    const hasDays = parsed?.days && Object.values(parsed.days).some((d) => (d.entries?.length || 0) > 0);
    return hasDays ? parsed : null;
  } catch {
    return null;
  }
}

function checkV1Migration() {
  const v1 = getV1Data();
  const has = !!v1;
  $("#v1-banner").hidden = !has;
  $("#btn-import-v1-settings").hidden = !has;
}

async function runV1Import() {
  const v1 = getV1Data();
  if (!v1) return;
  try {
    const res = await api.importV1(v1);
    localStorage.setItem("fitfood:v2:v1imported", "1");
    checkV1Migration();
    toast(`${res.imported} entrée(s) v1 importée(s) dans ton compte !`);
    await loadDay(state.date);
    const me = await api.me();
    if (me.settings) {
      state.settings = { ...state.settings, ...me.settings };
      renderSettingsForm();
    }
  } catch (e) {
    toast(e.message || "Erreur lors de l'import v1");
  }
}

// ---- Day View ----

async function loadDay(date, { autoHealth = false } = {}) {
  state.date = date;
  updateDateBar();

  const cached = cacheGet("day:" + date);
  if (cached) {
    state.day = cached;
    renderDay();
  }

  if (!navigator.onLine) {
    setSyncState("offline", "Hors ligne");
    if (!cached) {
      state.day = { date, entries: [], burn: {}, yesterdayMeals: {} };
      renderDay();
    }
    return;
  }

  try {
    setSyncState("syncing", "Synchro…");
    const day = await api.getDay(date);
    state.day = day;
    cacheSet("day:" + date, day);
    setSyncState("synced", "Synchronisé");
    renderDay();

    if (autoHealth && state.connected && date <= today()) {
      const last = state.lastHealthFetch[date] || 0;
      const stale = Date.now() - last > 5 * 60 * 1000;
      const missingBurn = day.burn?.googleTotalKcal == null;
      if (stale || missingBurn) {
        refreshGoogleHealth(date, true);
      }
    }
  } catch (e) {
    if (e.status === 401) {
      $("#welcome-screen").hidden = false;
      $("#app-shell").hidden = true;
      return;
    }
    setSyncState("offline", "Hors ligne");
  }
}

async function refreshGoogleHealth(date = state.date, silent = false) {
  if (!state.connected) return;
  const btn = $("#btn-health-refresh");
  btn.classList.add("spinning");
  state.lastHealthFetch[date] = Date.now();
  try {
    const res = await api.fetchGoogleCalories(date);
    if (state.date === date) {
      state.day.burn = {
        ...state.day.burn,
        date,
        googleTotalKcal: res.totalKcal ?? state.day.burn?.googleTotalKcal ?? null,
        googleActiveKcal: res.activeKcal ?? state.day.burn?.googleActiveKcal ?? null,
        googleFetchedAt: res.fetchedAt || Date.now(),
      };
      cacheSet("day:" + date, state.day);
      renderDay();
    }
    if (!silent) toast("Dépense Google Health actualisée");
  } catch (e) {
    if (e.status === 401) {
      state.connected = false;
      updateAccountUI();
      if (!silent) toast("Session Google Health expirée : reconnecte ton compte");
    } else if (!silent) {
      toast(e.message || "Impossible de lire Google Health");
    }
  } finally {
    btn.classList.remove("spinning");
  }
}

function updateDateBar() {
  $("#date-text").textContent = formatDayLabel(state.date);
  $("#date-picker").value = state.date;
  $("#btn-next-day").disabled = state.date >= today();
}

function renderDay() {
  const s = computeDaySummary(state.day, state.settings);

  renderCalorieRing($("#calorie-ring"), s);

  // Mascotte Avo & Série (streak)
  const mood = computeMood(s, (state.day.entries || []).length);
  const buddy = $("#buddy-banner");
  buddy.dataset.tone = mood.tone;
  $("#buddy-avatar").innerHTML = renderBuddySVG(mood.face);
  $("#buddy-title").textContent = mood.title;
  $("#buddy-sub").textContent = mood.sub;

  const streak = state.day.streak || 0;
  const streakEl = $("#streak-badge");
  if (streak > 0) {
    streakEl.hidden = false;
    $("#streak-count").textContent = `${streak} j`;
  } else {
    streakEl.hidden = true;
  }

  $("#stat-consumed").textContent = fmtInt(s.consumed);

  const burnedLabel = $("#stat-burned-label");
  const burnedVal = $("#stat-burned");
  const burnedHint = $("#stat-burned-hint");
  burnedLabel.textContent = s.estimated ? "Dépensé (est.)" : "Dépensé";
  burnedVal.textContent = s.burned != null ? fmtInt(s.burned) : "—";
  if (s.source === "google") {
    burnedHint.textContent =
      s.estimated && s.burnedSoFar != null
        ? `${fmtInt(s.burnedSoFar)} déjà · Google`
        : s.activeKcal != null
          ? `dont ${fmtInt(s.activeKcal)} actif`
          : "Google Health";
  } else if (s.source === "manual") {
    burnedHint.textContent = "Saisie manuelle";
  } else if (s.source === "profile") {
    burnedHint.textContent = "Estimé via profil";
  } else {
    burnedHint.textContent = "Cliquer pour saisir";
  }

  const defEl = $("#stat-deficit");
  const defLabel = $("#stat-deficit-label");
  const defHint = $("#stat-deficit-hint");
  defEl.classList.remove("val-ok", "val-warn", "val-danger");
  if (s.deficit == null) {
    defLabel.textContent = "Déficit";
    defEl.textContent = "—";
    defHint.textContent = `Obj. ${fmtInt(s.goal)} kcal`;
  } else if (s.deficit >= 0) {
    defLabel.textContent = "Déficit";
    defEl.textContent = fmtInt(s.deficit);
    defEl.classList.add(s.deficit >= s.goal ? "val-ok" : "val-warn");
    defHint.textContent = `Obj. ${fmtInt(s.goal)} kcal`;
  } else {
    defLabel.textContent = "Surplus";
    defEl.textContent = `+${fmtInt(Math.abs(s.deficit))}`;
    defEl.classList.add("val-danger");
    defHint.textContent = `Obj. −${fmtInt(s.goal)} kcal`;
  }

  // Macros
  updateMacroBar("p", s.protein, s.macroGoals.protein);
  updateMacroBar("c", s.carbs, s.macroGoals.carbs);
  updateMacroBar("f", s.fat, s.macroGoals.fat);

  // Repas
  renderMeals();
}

function updateMacroBar(key, current, target) {
  $(`#macro-${key}-text`).textContent = `${fmtInt(current)} / ${fmtInt(target)} g`;
  const pct = target > 0 ? Math.min(100, Math.round((current / target) * 100)) : 0;
  $(`#macro-${key}-bar`).style.width = `${pct}%`;
}

function renderMeals() {
  const host = $("#meals-container");
  const entries = state.day.entries || [];
  const yMeals = state.day.yesterdayMeals || {};

  host.innerHTML = "";
  for (const meal of MEALS) {
    const list = entries.filter((e) => e.meal === meal.id);
    const totalKcal = Math.round(list.reduce((s, e) => s + (e.kcal || 0), 0));
    const totalP = Math.round(list.reduce((s, e) => s + (e.protein || 0), 0));
    const totalC = Math.round(list.reduce((s, e) => s + (e.carbs || 0), 0));
    const totalF = Math.round(list.reduce((s, e) => s + (e.fat || 0), 0));

    const card = document.createElement("article");
    card.className = "card meal-card";
    card.dataset.meal = meal.id;

    const head = document.createElement("div");
    head.className = "meal-head";
    head.innerHTML = `
      <div class="meal-title-wrap">
        <div class="meal-icon" aria-hidden="true">${meal.icon}</div>
        <div>
          <h3>${meal.label}</h3>
          <div class="meal-meta num">
            <span>${totalKcal > 0 ? `${fmtInt(totalKcal)} kcal` : meal.emptyHint}</span>
            ${totalKcal > 0 ? `<span>P ${totalP}g · G ${totalC}g · L ${totalF}g</span>` : ""}
          </div>
        </div>
      </div>
      <div class="meal-actions"></div>
    `;
    const actions = $(".meal-actions", head);

    if (list.length === 0 && (yMeals[meal.id] || 0) > 0) {
      const copyBtn = document.createElement("button");
      copyBtn.type = "button";
      copyBtn.className = "meal-copy-btn";
      copyBtn.textContent = "Copier hier";
      copyBtn.onclick = () => copyYesterdayMeal(meal.id);
      actions.appendChild(copyBtn);
    }

    const addBtn = document.createElement("button");
    addBtn.type = "button";
    addBtn.className = "meal-add-btn";
    addBtn.setAttribute("aria-label", `Ajouter à ${meal.label}`);
    addBtn.textContent = "+";
    addBtn.onclick = () => openAddSheet(meal.id);
    actions.appendChild(addBtn);

    card.appendChild(head);

    if (list.length > 0) {
      const ul = document.createElement("ul");
      ul.className = "entry-list";
      for (const entry of list) {
        const li = document.createElement("li");
        const btn = document.createElement("button");
        btn.type = "button";
        btn.className = "entry-btn";
        const gramsPart = entry.grams > 0 ? `${fmtDec(entry.grams)} g` : "Saisie rapide";
        const brandPart = entry.brand ? ` · ${entry.brand}` : "";
        const macrosPart =
          entry.protein > 0 || entry.carbs > 0 || entry.fat > 0
            ? `P ${fmtDec(entry.protein)} · G ${fmtDec(entry.carbs)} · L ${fmtDec(entry.fat)}`
            : "";
        btn.innerHTML = `
          <div class="entry-main">
            <span class="entry-name"></span>
            <span class="entry-sub"><span></span>${macrosPart ? `<span>${macrosPart}</span>` : ""}</span>
          </div>
          <span class="entry-kcal num">${fmtInt(entry.kcal)} kcal</span>
        `;
        $(".entry-name", btn).textContent = entry.name;
        $(".entry-sub span", btn).textContent = `${gramsPart}${brandPart}`;
        btn.onclick = () => openEditSheet(entry);
        li.appendChild(btn);
        ul.appendChild(li);
      }
      card.appendChild(ul);
    }

    host.appendChild(card);
  }
}

async function copyYesterdayMeal(mealId) {
  const fromDate = shiftIso(state.date, -1);
  try {
    const res = await api.copyMeal({
      fromDate,
      fromMeal: mealId,
      toDate: state.date,
      toMeal: mealId,
    });
    if (res.ok && res.data?.entries?.length) {
      state.day.entries.push(...res.data.entries);
      cacheSet("day:" + state.date, state.day);
      renderDay();
      burstConfetti($("#calorie-ring"), 22);
      toast(`${res.data.entries.length} aliment(s) copié(s) depuis hier ✨`);
    } else if (res.queued) {
      toast("Copie en file d'attente (hors ligne)");
    }
  } catch (e) {
    toast(e.message || "Impossible de copier le repas");
  }
}

// ---- Add Food Bottom Sheet ----

function openAddSheet(mealId = defaultMeal()) {
  state.addMeal = mealId;
  state.selectedFood = null;
  renderMealPills();
  setAddMode("search");
  $("#panel-portion").hidden = true;
  $("#add-mode-tabs").hidden = false;
  $("#sheet-add").hidden = false;
  document.body.style.overflow = "hidden";
  setTimeout(() => $("#search-input").focus(), 60);
  if (!$("#search-input").value.trim()) {
    renderInitialSearchSuggestions();
  }
}

function closeSheets() {
  $$(".sheet-backdrop").forEach((el) => (el.hidden = true));
  document.body.style.overflow = "";
}

function renderMealPills() {
  const host = $("#add-meal-pills");
  host.innerHTML = "";
  for (const m of MEALS) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "meal-pill" + (state.addMeal === m.id ? " active" : "");
    btn.textContent = m.short;
    btn.onclick = () => {
      state.addMeal = m.id;
      renderMealPills();
    };
    host.appendChild(btn);
  }
}

function setAddMode(mode) {
  state.addMode = mode;
  state.selectedFood = null;
  $("#panel-portion").hidden = true;
  $("#add-mode-tabs").hidden = false;
  $$("#add-mode-tabs .sheet-tab").forEach((b) => b.classList.toggle("active", b.dataset.mode === mode));
  $("#panel-search").hidden = mode !== "search";
  $("#panel-saved").hidden = mode !== "saved";
  $("#panel-quick").hidden = mode !== "quick";
  $("#panel-custom").hidden = mode !== "custom";

  if (mode === "saved") renderSavedPanel();
  if (mode === "custom") renderCustomFoodsPanel();
  if (mode === "quick") setTimeout(() => $("#quick-kcal").focus(), 50);
}

async function loadSavedFoods() {
  const cached = cacheGet("savedFoods");
  if (cached) state.savedFoods = cached;
  try {
    const data = await api.savedFoods();
    state.savedFoods = data;
    cacheSet("savedFoods", data);
    if (state.addMode === "saved") renderSavedPanel();
    if (state.addMode === "custom") renderCustomFoodsPanel();
    if (state.addMode === "search" && !$("#search-input").value.trim()) {
      renderInitialSearchSuggestions();
    }
  } catch {}
}

function renderInitialSearchSuggestions() {
  const host = $("#search-results");
  const status = $("#search-status-bar");
  const combined = [
    ...(state.savedFoods.favorites || []),
    ...(state.savedFoods.recents || []).filter(
      (r) => !(state.savedFoods.favorites || []).some((f) => f.key === r.key)
    ),
  ].slice(0, 12);

  if (combined.length > 0) {
    status.hidden = false;
    status.innerHTML = `<span>Tes favoris &amp; récents — ou tape un aliment</span>`;
    renderFoodList(host, combined);
  } else {
    status.hidden = false;
    status.innerHTML = `<span>Base française instantanée + Open Food Facts + scanner</span>`;
    host.innerHTML = "";
  }
}

function onSearchInput() {
  const q = $("#search-input").value.trim();
  clearTimeout(state.searchTimer);
  if (state.searchAbort) state.searchAbort.abort();

  if (!q) {
    renderInitialSearchSuggestions();
    return;
  }

  // Si code-barre (8-14 chiffres), lookup direct
  if (/^[0-9]{8,14}$/.test(q)) {
    lookupBarcode(q);
    return;
  }

  // Phase 1 : recherche locale instantanée (0 ms : perso + favoris + Ciqual)
  runSearch(q, false);

  // Phase 2 : enrichissement Open Food Facts après court debounce
  if (q.length >= 2) {
    state.searchTimer = setTimeout(() => runSearch(q, true), 260);
  }
}

async function runSearch(q, includeOff) {
  if (state.searchAbort) state.searchAbort.abort();
  const ac = new AbortController();
  state.searchAbort = ac;

  const status = $("#search-status-bar");
  if (includeOff) {
    status.hidden = false;
    status.innerHTML = `<span>Recherche Open Food Facts…</span>`;
  }

  try {
    const res = await api.searchFoods(q, includeOff, ac.signal);
    if ($("#search-input").value.trim() !== q) return;
    renderFoodList($("#search-results"), res.results || []);

    status.hidden = false;
    if (!includeOff) {
      status.innerHTML = `<span>${res.results.length} résultat(s) local · recherche OFF…</span>`;
    } else if (res.offStatus === "degraded") {
      status.innerHTML = `<span>Base locale (${res.results.length}) · Open Food Facts saturé</span>
        <button type="button" id="btn-retry-off">Réessayer</button>`;
      $("#btn-retry-off", status).onclick = () => runSearch(q, true);
    } else if (res.offStatus === "cached" || res.offStatus === "stale") {
      status.innerHTML = `<span>${res.results.length} résultat(s) (cache instantané)</span>`;
    } else {
      status.innerHTML = `<span>${res.results.length} résultat(s) · Base locale + Open Food Facts</span>`;
    }
  } catch (e) {
    if (e.name === "AbortError") return;
    status.hidden = false;
    status.innerHTML = `<span>Hors ligne : résultats locaux uniquement</span>`;
  }
}

async function lookupBarcode(ean) {
  const status = $("#search-status-bar");
  status.hidden = false;
  status.innerHTML = `<span>Recherche du code-barre ${ean}…</span>`;
  try {
    const food = await api.foodByEan(ean);
    status.hidden = true;
    openPortionStep(food);
  } catch (e) {
    status.innerHTML = `<span>${e.message}</span><button type="button" id="btn-create-from-miss">Créer</button>`;
    $("#btn-create-from-miss", status).onclick = () => {
      setAddMode("custom");
      $("#create-custom-details").open = true;
      $("#cf-name").focus();
    };
  }
}

function renderFoodList(ul, items, { deletableCustom = false } = {}) {
  ul.innerHTML = "";
  if (!items || items.length === 0) {
    ul.innerHTML = `<li class="muted-sm" style="padding:12px 4px">Aucun aliment trouvé.</li>`;
    return;
  }
  for (const food of items) {
    const li = document.createElement("li");
    li.className = "food-row";

    const thumbHtml = food.image
      ? `<img class="food-thumb" src="${food.image}" alt="" loading="lazy" />`
      : `<div class="food-thumb" aria-hidden="true">${food.source === "ciqual" ? "🥗" : food.source === "custom" ? "⭐" : "📦"}</div>`;

    const badge =
      food.source === "ciqual"
        ? `<span class="src-badge local">Base FR</span>`
        : food.source === "custom"
          ? `<span class="src-badge local">Perso</span>`
          : food.source === "favorite"
            ? `<span class="src-badge local">Favori</span>`
            : "";

    li.innerHTML = `
      ${thumbHtml}
      <div class="food-info">
        <div class="food-name"></div>
        <div class="food-meta">
          ${badge}
          <span class="f-brand"></span>
          <span class="num">P ${fmtDec(food.protein100g)} · G ${fmtDec(food.carbs100g)} · L ${fmtDec(food.fat100g)}</span>
        </div>
      </div>
      <div class="food-right">
        <span class="food-kcal num">${fmtInt(food.kcal100g)}<small class="muted-sm"> /100g</small></span>
      </div>
    `;
    $(".food-name", li).textContent = food.name;
    $(".f-brand", li).textContent = food.brand && food.source !== "ciqual" ? food.brand : "";

    const right = $(".food-right", li);
    if (deletableCustom) {
      const del = document.createElement("button");
      del.type = "button";
      del.className = "mini-del";
      del.textContent = "✕";
      del.title = "Supprimer";
      del.onclick = async (ev) => {
        ev.stopPropagation();
        await api.deleteCustomFood(food.key);
        toast("Aliment supprimé");
        loadSavedFoods();
      };
      right.appendChild(del);
    } else {
      const star = document.createElement("button");
      star.type = "button";
      star.className = "star-btn" + (food.isFavorite ? " active" : "");
      star.textContent = food.isFavorite ? "★" : "☆";
      star.title = "Favori";
      star.onclick = async (ev) => {
        ev.stopPropagation();
        await handleToggleFav(food, star);
      };
      right.appendChild(star);
    }

    li.onclick = () => openPortionStep(food);
    ul.appendChild(li);
  }
}

async function handleToggleFav(food, btn) {
  try {
    const res = await api.toggleFavorite(food);
    food.isFavorite = !!res.isFavorite;
    btn.classList.toggle("active", food.isFavorite);
    btn.textContent = food.isFavorite ? "★" : "☆";
    loadSavedFoods();
  } catch {
    toast("Impossible de modifier le favori hors ligne");
  }
}

function renderSavedPanel() {
  renderFoodList($("#favorites-list"), state.savedFoods.favorites || []);
  renderFoodList($("#recents-list"), state.savedFoods.recents || []);
}

function renderCustomFoodsPanel() {
  const items = (state.savedFoods.customFoods || []).map((c) => ({
    key: c.id,
    ean: c.id,
    name: c.name,
    brand: c.brand || "Mon aliment",
    image: "",
    kcal100g: c.kcal100g,
    protein100g: c.protein100g,
    carbs100g: c.carbs100g,
    fat100g: c.fat100g,
    servingGrams: c.servingGrams,
    servingSize: c.servingSize,
    source: "custom",
    isFavorite: c.isFavorite,
  }));
  renderFoodList($("#custom-foods-list"), items, { deletableCustom: true });
}

function openPortionStep(food) {
  state.selectedFood = food;
  $("#panel-search").hidden = true;
  $("#panel-saved").hidden = true;
  $("#panel-quick").hidden = true;
  $("#panel-custom").hidden = true;
  $("#add-mode-tabs").hidden = true;
  $("#panel-portion").hidden = false;

  const img = $("#p-img");
  if (food.image) {
    img.src = food.image;
    img.hidden = false;
  } else {
    img.hidden = true;
  }
  $("#p-name").textContent = food.name;
  $("#p-brand").textContent = `${food.brand ? food.brand + " · " : ""}${fmtInt(food.kcal100g)} kcal / 100 g`;
  const favBtn = $("#btn-p-fav");
  favBtn.classList.toggle("active", !!food.isFavorite);
  favBtn.textContent = food.isFavorite ? "★" : "☆";

  const defaultG = food.servingGrams && food.servingGrams > 0 ? Math.round(food.servingGrams) : 100;
  $("#p-grams").value = defaultG;

  // Portion chips intelligentes
  const chipsHost = $("#p-chips");
  chipsHost.innerHTML = "";
  const chips = [];
  if (food.servingGrams && food.servingGrams > 0) {
    chips.push({ label: food.servingSize || `Portion (${Math.round(food.servingGrams)} g)`, g: Math.round(food.servingGrams) });
  }
  for (const g of [50, 100, 150, 200, 250]) {
    if (!chips.some((c) => c.g === g)) chips.push({ label: `${g} g`, g });
  }
  for (const ch of chips.slice(0, 6)) {
    const b = document.createElement("button");
    b.type = "button";
    b.className = "chip";
    b.textContent = ch.label;
    b.onclick = () => {
      $("#p-grams").value = ch.g;
      updatePortionPreview();
    };
    chipsHost.appendChild(b);
  }
  updatePortionPreview();
  setTimeout(() => $("#p-grams").select(), 40);
}

function updatePortionPreview() {
  const f = state.selectedFood;
  if (!f) return;
  const g = Math.max(0, parseFloat($("#p-grams").value) || 0);
  const ratio = g / 100;
  $("#p-kcal-preview").textContent = fmtInt(f.kcal100g * ratio);
  $("#p-p-preview").textContent = fmtDec(f.protein100g * ratio);
  $("#p-c-preview").textContent = fmtDec(f.carbs100g * ratio);
  $("#p-f-preview").textContent = fmtDec(f.fat100g * ratio);
}

async function submitPortion(e) {
  e.preventDefault();
  const f = state.selectedFood;
  if (!f) return;
  const grams = parseFloat($("#p-grams").value);
  if (!Number.isFinite(grams) || grams <= 0) return;

  const id = crypto.randomUUID ? crypto.randomUUID() : String(Date.now());
  const payload = {
    id,
    date: state.date,
    meal: state.addMeal,
    ean: f.ean || "",
    name: f.name,
    brand: f.brand || "",
    image: f.image || "",
    grams,
    kcal100g: f.kcal100g,
    protein100g: f.protein100g || 0,
    carbs100g: f.carbs100g || 0,
    fat100g: f.fat100g || 0,
    servingGrams: f.servingGrams || null,
    servingSize: f.servingSize || null,
  };

  // Mise à jour optimiste immédiate
  const ratio = grams / 100;
  const optimistic = {
    ...payload,
    kcal: Math.round(f.kcal100g * ratio * 10) / 10,
    protein: Math.round((f.protein100g || 0) * ratio * 10) / 10,
    carbs: Math.round((f.carbs100g || 0) * ratio * 10) / 10,
    fat: Math.round((f.fat100g || 0) * ratio * 10) / 10,
    createdAt: Date.now(),
    updatedAt: Date.now(),
  };
  const wasEmpty = (state.day.entries || []).length === 0;
  const prevSummary = computeDaySummary(state.day, state.settings);
  state.day.entries.push(optimistic);
  if (wasEmpty && (state.day.streak || 0) === 0) state.day.streak = 1;
  cacheSet("day:" + state.date, state.day);
  renderDay();
  pulseHeroRing();
  closeSheets();
  const nextSummary = computeDaySummary(state.day, state.settings);
  const hitProtein =
    nextSummary.macroGoals.protein > 0 &&
    prevSummary.protein < nextSummary.macroGoals.protein &&
    nextSummary.protein >= nextSummary.macroGoals.protein &&
    !state.celebratedProtein[state.date];
  if (wasEmpty || hitProtein) {
    if (hitProtein) state.celebratedProtein[state.date] = true;
    burstConfetti($("#calorie-ring"), hitProtein ? 34 : 24);
    toast(hitProtein ? "Objectif protéines atteint ! 💪🎉" : `${f.name} ajouté (${fmtInt(optimistic.kcal)} kcal) ✨`);
  } else {
    toast(`${f.name} ajouté (${fmtInt(optimistic.kcal)} kcal)`);
  }

  try {
    const res = await api.addEntry(payload);
    if (res.ok && res.data) {
      const idx = state.day.entries.findIndex((x) => x.id === id);
      if (idx >= 0) state.day.entries[idx] = res.data;
      cacheSet("day:" + state.date, state.day);
      loadSavedFoods();
    }
  } catch (err) {
    state.day.entries = state.day.entries.filter((x) => x.id !== id);
    renderDay();
    toast(err.message || "Erreur lors de l'ajout");
  }
}

async function submitQuickAdd(e) {
  e.preventDefault();
  const kcal = parseFloat($("#quick-kcal").value);
  if (!Number.isFinite(kcal) || kcal <= 0) return;
  const name = $("#quick-name").value.trim() || "Saisie rapide";
  const protein = parseFloat($("#quick-p").value) || 0;
  const carbs = parseFloat($("#quick-c").value) || 0;
  const fat = parseFloat($("#quick-f").value) || 0;
  const id = crypto.randomUUID ? crypto.randomUUID() : String(Date.now());

  const payload = {
    id,
    date: state.date,
    meal: state.addMeal,
    name,
    grams: 0,
    kcal100g: kcal,
    quick: true,
    kcal,
    protein,
    carbs,
    fat,
  };

  const wasEmpty = (state.day.entries || []).length === 0;
  state.day.entries.push({
    ...payload,
    ean: "",
    brand: "",
    protein100g: protein,
    carbs100g: carbs,
    fat100g: fat,
    createdAt: Date.now(),
    updatedAt: Date.now(),
  });
  cacheSet("day:" + state.date, state.day);
  renderDay();
  pulseHeroRing();
  if (wasEmpty) burstConfetti($("#calorie-ring"), 22);
  e.target.reset();
  closeSheets();
  toast(`${name} ajouté (${fmtInt(kcal)} kcal) ✨`);

  try {
    await api.addEntry(payload);
  } catch (err) {
    toast(err.message || "Erreur saisie rapide");
  }
}

async function submitCustomFood(e) {
  e.preventDefault();
  const payload = {
    name: $("#cf-name").value.trim(),
    brand: $("#cf-brand").value.trim(),
    kcal100g: parseFloat($("#cf-kcal").value) || 0,
    protein100g: parseFloat($("#cf-p").value) || 0,
    carbs100g: parseFloat($("#cf-c").value) || 0,
    fat100g: parseFloat($("#cf-f").value) || 0,
    servingGrams: parseFloat($("#cf-serving").value) || null,
    servingSize: $("#cf-serving").value ? `${$("#cf-serving").value} g` : "",
  };
  if (!payload.name) return;
  try {
    const created = await api.createCustomFood(payload);
    e.target.reset();
    $("#create-custom-details").open = false;
    toast(`« ${created.name} » enregistré`);
    await loadSavedFoods();
    openPortionStep({
      key: created.id,
      ean: created.id,
      name: created.name,
      brand: created.brand || "Mon aliment",
      image: "",
      kcal100g: created.kcal100g,
      protein100g: created.protein100g,
      carbs100g: created.carbs100g,
      fat100g: created.fat100g,
      servingGrams: created.servingGrams,
      servingSize: created.servingSize,
      source: "custom",
      isFavorite: created.isFavorite,
    });
  } catch (err) {
    toast(err.message || "Erreur création aliment");
  }
}

// ---- Edit Entry Sheet ----

function openEditSheet(entry) {
  state.editingEntry = { ...entry };
  $("#edit-name").value = entry.name;
  $("#edit-meal").value = entry.meal;
  const isQuick = entry.grams <= 0;
  $("#edit-grams-wrap").hidden = isQuick;
  $("#edit-kcal-wrap").hidden = !isQuick;
  if (isQuick) {
    $("#edit-kcal").value = Math.round(entry.kcal);
  } else {
    $("#edit-grams").value = entry.grams;
  }
  updateEditPreview();
  $("#sheet-edit").hidden = false;
  document.body.style.overflow = "hidden";
}

function updateEditPreview() {
  const e = state.editingEntry;
  if (!e) return;
  if (e.grams <= 0) {
    const k = parseFloat($("#edit-kcal").value) || 0;
    $("#edit-preview-kcal").textContent = fmtInt(k);
    $("#edit-preview-p").textContent = fmtDec(e.protein);
    $("#edit-preview-c").textContent = fmtDec(e.carbs);
    $("#edit-preview-f").textContent = fmtDec(e.fat);
  } else {
    const g = Math.max(0, parseFloat($("#edit-grams").value) || 0);
    const r = g / 100;
    $("#edit-preview-kcal").textContent = fmtInt(e.kcal100g * r);
    $("#edit-preview-p").textContent = fmtDec(e.protein100g * r);
    $("#edit-preview-c").textContent = fmtDec(e.carbs100g * r);
    $("#edit-preview-f").textContent = fmtDec(e.fat100g * r);
  }
}

async function submitEditEntry(e) {
  e.preventDefault();
  const cur = state.editingEntry;
  if (!cur) return;
  const isQuick = cur.grams <= 0;
  const patch = {
    name: $("#edit-name").value.trim() || cur.name,
    meal: $("#edit-meal").value,
  };
  if (isQuick) {
    patch.kcal = parseFloat($("#edit-kcal").value) || 0;
  } else {
    patch.grams = parseFloat($("#edit-grams").value) || cur.grams;
  }

  // Optimistic update
  const idx = state.day.entries.findIndex((x) => x.id === cur.id);
  if (idx >= 0) {
    const next = { ...state.day.entries[idx], ...patch };
    if (!isQuick) {
      const r = next.grams / 100;
      next.kcal = Math.round(next.kcal100g * r * 10) / 10;
      next.protein = Math.round(next.protein100g * r * 10) / 10;
      next.carbs = Math.round(next.carbs100g * r * 10) / 10;
      next.fat = Math.round(next.fat100g * r * 10) / 10;
    }
    state.day.entries[idx] = next;
    cacheSet("day:" + state.date, state.day);
    renderDay();
  }
  closeSheets();

  try {
    const res = await api.updateEntry(cur.id, patch);
    if (res.ok && res.data && idx >= 0) {
      state.day.entries[idx] = res.data;
      cacheSet("day:" + state.date, state.day);
      renderDay();
    }
    toast("Entrée modifiée");
  } catch (err) {
    toast(err.message || "Erreur de modification");
    loadDay(state.date);
  }
}

async function handleDeleteEntry() {
  const cur = state.editingEntry;
  if (!cur) return;
  closeSheets();
  state.day.entries = state.day.entries.filter((x) => x.id !== cur.id);
  cacheSet("day:" + state.date, state.day);
  renderDay();

  try {
    await api.deleteEntry(cur.id);
    toast(`« ${cur.name} » supprimé`, "Annuler", async () => {
      const restore = {
        id: cur.id,
        date: cur.date,
        meal: cur.meal,
        ean: cur.ean,
        name: cur.name,
        brand: cur.brand,
        grams: cur.grams,
        kcal100g: cur.kcal100g,
        protein100g: cur.protein100g,
        carbs100g: cur.carbs100g,
        fat100g: cur.fat100g,
        quick: cur.grams <= 0,
        kcal: cur.kcal,
        protein: cur.protein,
        carbs: cur.carbs,
        fat: cur.fat,
      };
      state.day.entries.push(cur);
      cacheSet("day:" + state.date, state.day);
      renderDay();
      await api.addEntry(restore);
    });
  } catch (err) {
    toast(err.message || "Erreur suppression");
    loadDay(state.date);
  }
}

// ---- Manual Burn Sheet ----

function openBurnSheet() {
  const b = state.day.burn || {};
  $("#burn-input").value = b.manualKcal ?? "";
  $("#sheet-burn").hidden = false;
  document.body.style.overflow = "hidden";
  setTimeout(() => $("#burn-input").focus(), 50);
}

async function saveManualBurn(val) {
  state.day.burn = { ...state.day.burn, date: state.date, manualKcal: val };
  cacheSet("day:" + state.date, state.day);
  renderDay();
  closeSheets();
  try {
    await api.setManualBurn(state.date, val);
    toast(val ? `Dépense fixée à ${fmtInt(val)} kcal` : "Dépense remise en automatique");
  } catch (err) {
    toast(err.message || "Erreur enregistrement dépense");
  }
}

// ---- Barcode Scanner ----

async function startScanner() {
  if (!("BarcodeDetector" in window)) {
    toast("Scanner caméra non supporté par ce navigateur — saisis le code-barre dans la barre.");
    return;
  }
  const dlg = $("#scan-dialog");
  const video = $("#scan-video");
  try {
    const stream = await navigator.mediaDevices.getUserMedia({
      video: { facingMode: { ideal: "environment" } },
    });
    state.scanStream = stream;
    video.srcObject = stream;
    await video.play();
    dlg.showModal();

    const detector = new window.BarcodeDetector({
      formats: ["ean_13", "ean_8", "upc_a", "upc_e"],
    });
    const tick = async () => {
      if (!state.scanStream) return;
      try {
        const codes = await detector.detect(video);
        if (codes.length > 0 && codes[0].rawValue) {
          const ean = codes[0].rawValue.trim();
          stopScanner();
          $("#search-input").value = ean;
          lookupBarcode(ean);
          return;
        }
      } catch {}
      state.scanTimer = requestAnimationFrame(tick);
    };
    state.scanTimer = requestAnimationFrame(tick);
  } catch {
    toast("Accès à la caméra refusé ou indisponible");
  }
}

function stopScanner() {
  if (state.scanTimer) cancelAnimationFrame(state.scanTimer);
  state.scanTimer = null;
  if (state.scanStream) {
    state.scanStream.getTracks().forEach((t) => t.stop());
    state.scanStream = null;
  }
  const dlg = $("#scan-dialog");
  if (dlg.open) dlg.close();
}

// ---- Trends View ----

async function loadTrends() {
  const key = `trends:${state.trendsRange}`;
  const cached = cacheGet(key);
  if (cached) {
    state.trends = cached;
    renderTrends();
  }
  try {
    const data = await api.getTrends(state.trendsRange, today());
    state.trends = data;
    cacheSet(key, data);
    renderTrends();
  } catch {
    if (!cached) toast("Impossible de charger les tendances hors ligne");
  }
}

function renderTrends() {
  const t = state.trends;
  if (!t) return;

  $("#tr-avg-deficit").textContent =
    t.avgDeficit != null ? `${t.avgDeficit >= 0 ? "" : "+"}${fmtInt(Math.abs(t.avgDeficit))}` : "—";
  $("#tr-avg-consumed").textContent = t.loggedDays > 0 ? fmtInt(t.avgConsumed) : "—";
  $("#tr-logged-days").textContent = `${t.loggedDays} jour${t.loggedDays > 1 ? "s" : ""} noté${t.loggedDays > 1 ? "s" : ""}`;
  $("#tr-avg-burned").textContent = t.avgBurned != null ? fmtInt(t.avgBurned) : "—";

  if (t.latestWeight) {
    $("#tr-weight-latest").textContent = `${fmtDec(t.latestWeight.weightKg)} kg`;
    $("#tr-weight-delta").textContent =
      t.weightDelta != null
        ? `${t.weightDelta > 0 ? "+" : ""}${fmtDec(t.weightDelta)} kg sur ${state.trendsRange}j`
        : `Le ${formatShortDate(t.latestWeight.date)}`;
  } else {
    $("#tr-weight-latest").textContent = "—";
    $("#tr-weight-delta").textContent = "Aucune pesée";
  }

  renderCaloriesChart($("#cal-chart"), $("#cal-chart-tip"), t.days, state.settings.deficitGoal || 700);
  renderWeightChart($("#weight-chart"), t.weights);
  renderMacroDist($("#macro-dist-chart"), t);

  const wList = $("#weight-list");
  wList.innerHTML = "";
  const recentW = [...(t.weights || [])].reverse().slice(0, 6);
  for (const w of recentW) {
    const li = document.createElement("li");
    li.innerHTML = `<span><strong>${fmtDec(w.weightKg)} kg</strong> · <span class="muted-sm">${formatShortDate(w.date)}${w.note ? " — " + w.note : ""}</span></span>`;
    const del = document.createElement("button");
    del.type = "button";
    del.className = "mini-del";
    del.textContent = "✕";
    del.onclick = async () => {
      await api.deleteWeight(w.date);
      toast("Pesée supprimée");
      loadTrends();
    };
    li.appendChild(del);
    wList.appendChild(li);
  }
}

function openWeightSheet() {
  $("#w-date").value = today();
  $("#w-kg").value = state.trends?.latestWeight?.weightKg ?? state.settings.weight ?? "";
  $("#w-note").value = "";
  $("#sheet-weight").hidden = false;
  document.body.style.overflow = "hidden";
  setTimeout(() => $("#w-kg").focus(), 50);
}

async function submitWeight(e) {
  e.preventDefault();
  const kg = parseFloat($("#w-kg").value);
  const date = $("#w-date").value || today();
  const note = $("#w-note").value.trim();
  if (!Number.isFinite(kg) || kg < 30 || kg > 300) return;
  closeSheets();
  try {
    await api.upsertWeight(date, kg, note);
    state.settings.weight = kg;
    cacheSet("settings", state.settings);
    renderSettingsForm();
    toast(`Pesée enregistrée : ${fmtDec(kg)} kg 🎉`);
    burstConfetti($("#weight-chart"), 24);
    loadTrends();
  } catch (err) {
    toast(err.message || "Erreur pesée");
  }
}

// ---- Settings ----

function renderSettingsForm() {
  const s = state.settings;
  $("#set-deficit").value = s.deficitGoal ?? 700;
  $("#set-weight").value = s.weight ?? "";
  $("#set-height").value = s.height ?? "";
  $("#set-age").value = s.age ?? "";
  $("#set-sex").value = s.sex ?? "";
  $("#set-activity").value = String(s.activity ?? 1.2);

  const isCustom = s.macroMode === "custom";
  $$("#macro-mode-toggle .seg-btn").forEach((b) =>
    b.classList.toggle("active", b.dataset.mode === (isCustom ? "custom" : "auto"))
  );
  $("#custom-macros-fields").hidden = !isCustom;
  const autoGoals = computeMacroGoals({ ...s, macroMode: "auto" }, 1800);
  $("#set-p-goal").value = s.proteinGoal ?? autoGoals.protein;
  $("#set-c-goal").value = s.carbsGoal ?? autoGoals.carbs;
  $("#set-f-goal").value = s.fatGoal ?? autoGoals.fat;
  $("#macro-auto-hint").textContent = isCustom
    ? "Tes objectifs manuels s'appliquent chaque jour."
    : `Calculés automatiquement selon ton poids et ton budget calorique du jour.`;

  const pb = profileBurn(s);
  const tdeeBox = $("#profile-tdee-box");
  if (pb) {
    tdeeBox.hidden = false;
    tdeeBox.innerHTML = `Métabolisme de base : <strong>${fmtInt(pb.bmr)} kcal</strong> · Dépense estimée : <strong>${fmtInt(pb.total)} kcal / jour</strong>`;
  } else {
    tdeeBox.hidden = true;
  }

  $$("#theme-toggle .seg-btn").forEach((b) =>
    b.classList.toggle("active", b.dataset.theme === (s.theme || "system"))
  );
  $$("#accent-swatches .swatch").forEach((b) =>
    b.classList.toggle("active", b.dataset.color.toLowerCase() === (s.accent || "").toLowerCase())
  );
}

let settingsSaveTimer = null;
function scheduleSaveSettings() {
  const num = (id) => {
    const v = parseFloat($(id).value);
    return Number.isFinite(v) ? v : null;
  };
  const int = (id) => {
    const v = parseInt($(id).value, 10);
    return Number.isFinite(v) ? v : null;
  };
  state.settings = {
    ...state.settings,
    deficitGoal: Math.max(0, int("#set-deficit") ?? 700),
    weight: num("#set-weight"),
    height: num("#set-height"),
    age: int("#set-age"),
    sex: $("#set-sex").value || null,
    activity: parseFloat($("#set-activity").value) || 1.2,
    proteinGoal: int("#set-p-goal"),
    carbsGoal: int("#set-c-goal"),
    fatGoal: int("#set-f-goal"),
  };
  cacheSet("settings", state.settings);
  applyAppearance(state.settings);
  renderSettingsForm();
  renderDay();

  clearTimeout(settingsSaveTimer);
  settingsSaveTimer = setTimeout(async () => {
    try {
      const res = await api.saveSettings(state.settings);
      if (res.ok && res.data) {
        state.settings = { ...state.settings, ...res.data };
        cacheSet("settings", state.settings);
      }
    } catch {}
  }, 400);
}

// ---- Navigation ----

function switchTab(tab) {
  state.tab = tab;
  $$(".tabbar .tab").forEach((b) => {
    const on = b.dataset.tab === tab;
    b.classList.toggle("active", on);
    if (on) b.setAttribute("aria-current", "page");
    else b.removeAttribute("aria-current");
  });
  $("#view-day").hidden = tab !== "day";
  $("#view-trends").hidden = tab !== "trends";
  $("#view-settings").hidden = tab !== "settings";
  $("#date-bar").hidden = tab !== "day";

  if (tab === "trends") loadTrends();
  if (tab === "settings") renderSettingsForm();
}

// ---- Event Bindings ----

function bindEvents() {
  // Tabs
  $$(".tabbar .tab").forEach((b) => (b.onclick = () => switchTab(b.dataset.tab)));

  // Date navigation
  $("#btn-prev-day").onclick = () => loadDay(shiftIso(state.date, -1), { autoHealth: true });
  $("#btn-next-day").onclick = () => {
    if (state.date < today()) loadDay(shiftIso(state.date, 1), { autoHealth: true });
  };
  $("#btn-date-label").onclick = () => {
    if (state.date !== today()) {
      loadDay(today(), { autoHealth: true });
    } else {
      const picker = $("#date-picker");
      if (picker.showPicker) picker.showPicker();
      else picker.click();
    }
  };
  $("#date-picker").onchange = (e) => {
    if (e.target.value) loadDay(e.target.value, { autoHealth: true });
  };

  // Top actions & FAB
  $("#btn-theme-quick").onclick = () => {
    const dark = isDarkActive(state.settings.theme || "system");
    state.settings.theme = dark ? "light" : "dark";
    scheduleSaveSettings();
    toast(dark ? "Mode clair activé ☀️" : "Mode sombre activé 🌙");
  };
  $("#btn-health-refresh").onclick = () => refreshGoogleHealth(state.date, false);
  $("#btn-quick-add-top").onclick = () => openAddSheet(defaultMeal());
  $("#btn-fab-add").onclick = () => openAddSheet(defaultMeal());

  // Interaction fun avec la mascotte Avo
  $("#buddy-banner").onclick = () => {
    const av = $("#buddy-avatar");
    av.classList.remove("wiggle");
    void av.offsetWidth;
    av.classList.add("wiggle");
    state.boopCount += 1;
    $("#buddy-sub").textContent = randomBoopQuote();
    if (state.boopCount % 3 === 0) {
      burstConfetti(av, 22);
    }
  };

  // Burn sheet
  $("#btn-edit-burn").onclick = openBurnSheet;
  $("#form-burn").onsubmit = (e) => {
    e.preventDefault();
    const v = parseFloat($("#burn-input").value);
    saveManualBurn(Number.isFinite(v) && v > 0 ? v : null);
  };
  $("#btn-clear-burn").onclick = () => saveManualBurn(null);

  // Add sheet
  $$("#add-mode-tabs .sheet-tab").forEach((b) => (b.onclick = () => setAddMode(b.dataset.mode)));
  $("#search-input").oninput = onSearchInput;
  $("#form-search").onsubmit = (e) => {
    e.preventDefault();
    const q = $("#search-input").value.trim();
    if (!q) return;
    if (/^[0-9]{8,14}$/.test(q)) lookupBarcode(q);
    else runSearch(q, true);
  };
  $("#btn-scan-barcode").onclick = startScanner;
  $("#btn-close-scan").onclick = stopScanner;
  $("#scan-dialog").addEventListener("close", stopScanner);

  $("#btn-portion-back").onclick = () => setAddMode(state.addMode);
  $("#btn-p-fav").onclick = () => {
    if (state.selectedFood) handleToggleFav(state.selectedFood, $("#btn-p-fav"));
  };
  $("#p-grams").oninput = updatePortionPreview;
  $$("#form-portion .step-btn").forEach((b) => {
    b.onclick = () => {
      const cur = parseFloat($("#p-grams").value) || 0;
      $("#p-grams").value = Math.max(1, Math.round(cur + Number(b.dataset.delta)));
      updatePortionPreview();
    };
  });
  $("#form-portion").onsubmit = submitPortion;
  $("#form-quick").onsubmit = submitQuickAdd;
  $("#form-custom-food").onsubmit = submitCustomFood;

  // Edit sheet
  $("#edit-grams").oninput = updateEditPreview;
  $("#edit-kcal").oninput = updateEditPreview;
  $$("#form-edit-entry .step-btn").forEach((b) => {
    b.onclick = () => {
      const cur = parseFloat($("#edit-grams").value) || 0;
      $("#edit-grams").value = Math.max(1, Math.round(cur + Number(b.dataset.editDelta)));
      updateEditPreview();
    };
  });
  $("#form-edit-entry").onsubmit = submitEditEntry;
  $("#btn-delete-entry").onclick = handleDeleteEntry;

  // Weight sheet & trends
  $$("#view-trends .seg-btn").forEach((b) => {
    b.onclick = () => {
      state.trendsRange = Number(b.dataset.range);
      $$("#view-trends .seg-btn").forEach((x) => x.classList.toggle("active", x === b));
      loadTrends();
    };
  });
  $("#btn-open-weight").onclick = openWeightSheet;
  $("#form-weight").onsubmit = submitWeight;

  // Settings
  $("#form-goals").addEventListener("input", scheduleSaveSettings);
  $("#form-profile").addEventListener("input", scheduleSaveSettings);
  $("#form-profile").addEventListener("change", scheduleSaveSettings);

  $$("#macro-mode-toggle .seg-btn").forEach((b) => {
    b.onclick = () => {
      state.settings.macroMode = b.dataset.mode;
      scheduleSaveSettings();
    };
  });
  $$("#theme-toggle .seg-btn").forEach((b) => {
    b.onclick = () => {
      state.settings.theme = b.dataset.theme;
      scheduleSaveSettings();
    };
  });
  $$("#accent-swatches .swatch").forEach((b) => {
    b.onclick = () => {
      state.settings.accent = b.dataset.color;
      scheduleSaveSettings();
    };
  });

  $("#btn-force-sync").onclick = async () => {
    await flushQueue();
    await loadDay(state.date, { autoHealth: true });
    await loadSavedFoods();
    toast("Compte synchronisé");
  };

  $("#btn-logout").onclick = async () => {
    await api.logout();
    location.reload();
  };

  $("#btn-import-v1-banner").onclick = runV1Import;
  $("#btn-import-v1-settings").onclick = runV1Import;

  $("#btn-export-json").onclick = async () => {
    try {
      const data = await api.exportData();
      const blob = new Blob([JSON.stringify(data, null, 2)], { type: "application/json" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `fitfood-backup-${today()}.json`;
      a.click();
      URL.revokeObjectURL(url);
    } catch {
      toast("Export impossible hors ligne");
    }
  };

  // Close sheets (backdrop, close btn, Escape)
  $$("[data-close-sheet]").forEach((b) => (b.onclick = closeSheets));
  $$(".sheet-backdrop").forEach((bg) => {
    bg.addEventListener("click", (e) => {
      if (e.target === bg) closeSheets();
    });
  });
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape") closeSheets();
  });

  // Auto-sync au retour en ligne ou au retour sur l'onglet (synchro multi-appareils temps réel !)
  window.addEventListener("online", async () => {
    await flushQueue();
    loadDay(state.date);
    if (state.tab === "trends") loadTrends();
  });
  window.addEventListener("offline", () => setSyncState("offline", "Hors ligne"));
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "visible" && navigator.onLine && !$("#app-shell").hidden) {
      flushQueue().then(() => {
        loadDay(state.date);
        if (state.tab === "trends") loadTrends();
      });
    }
  });
}

function pulseHeroRing() {
  const r = $("#calorie-ring");
  if (!r) return;
  r.classList.remove("pop-bounce");
  void r.offsetWidth;
  r.classList.add("pop-bounce");
}

init();
