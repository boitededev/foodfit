export const MEALS = [
  { id: "breakfast", label: "Petit-déjeuner", short: "Petit-déj", icon: "☀️", emptyHint: "Un petit café ou un bol ? ☕" },
  { id: "lunch", label: "Déjeuner", short: "Déjeuner", icon: "🥗", emptyHint: "Qu'est-ce qu'on mange ce midi ? 🍽️" },
  { id: "snack", label: "Collation", short: "Collation", icon: "🍓", emptyHint: "Un petit creux ? 🍎" },
  { id: "dinner", label: "Dîner", short: "Dîner", icon: "🌙", emptyHint: "Bon appétit ce soir ! 🍲" },
];

export function isoDate(d = new Date()) {
  const p = (n) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}

export function parseDate(s) {
  const [y, m, d] = s.split("-").map(Number);
  return new Date(y, m - 1, d);
}

export function shiftIso(dateStr, days) {
  const d = parseDate(dateStr);
  d.setDate(d.getDate() + days);
  return isoDate(d);
}

export const today = () => isoDate(new Date());

export function formatDayLabel(dateStr) {
  const t = today();
  if (dateStr === t) return "Aujourd'hui";
  if (dateStr === shiftIso(t, -1)) return "Hier";
  if (dateStr === shiftIso(t, 1)) return "Demain";
  return parseDate(dateStr).toLocaleDateString("fr-FR", {
    weekday: "short",
    day: "numeric",
    month: "short",
  });
}

export function formatShortDate(dateStr) {
  return parseDate(dateStr).toLocaleDateString("fr-FR", {
    day: "numeric",
    month: "short",
  });
}

export function defaultMeal(d = new Date()) {
  const h = d.getHours();
  if (h < 11) return "breakfast";
  if (h < 15) return "lunch";
  if (h < 18) return "snack";
  return "dinner";
}

export function fmtInt(n) {
  if (n == null || !Number.isFinite(n)) return "—";
  return Math.round(n).toLocaleString("fr-FR");
}

export function fmtDec(n) {
  if (n == null || !Number.isFinite(n)) return "—";
  return (Math.round(n * 10) / 10).toLocaleString("fr-FR", { maximumFractionDigits: 1 });
}

export function mifflinStJeor(settings) {
  if (!settings?.weight || !settings?.height || !settings?.age || !settings?.sex) return null;
  const adj = settings.sex === "male" ? 5 : -161;
  return Math.round(10 * settings.weight + 6.25 * settings.height - 5 * settings.age + adj);
}

export function profileBurn(settings) {
  const bmr = mifflinStJeor(settings);
  if (bmr == null) return null;
  const total = Math.round(bmr * (settings.activity || 1.2));
  return { bmr, total };
}

function projectedBurn(burn, date, settings) {
  if (date !== today() || !burn?.googleFetchedAt || burn.googleTotalKcal == null) return null;
  const elapsed = (burn.googleFetchedAt - parseDate(date).getTime()) / 86_400_000;
  if (elapsed <= 0 || elapsed >= 1) return null;
  const daily = profileBurn(settings)?.total;
  if (daily != null) {
    const rest = Math.round(daily * (1 - elapsed));
    return { total: Math.round(burn.googleTotalKcal) + rest, rest, method: "profile" };
  }
  if (elapsed < 1 / 24) return null;
  const active = burn.googleActiveKcal ?? 0;
  const resting = burn.googleTotalKcal - active;
  if (!(resting > 0)) return null;
  const total = Math.round(active + resting / elapsed);
  return { total, rest: total - Math.round(burn.googleTotalKcal), method: "pace" };
}

export function computeDaySummary(day, settings) {
  const entries = day?.entries ?? [];
  const burn = day?.burn ?? {};
  const consumed = Math.round(entries.reduce((s, e) => s + (e.kcal || 0), 0));
  const protein = Math.round(entries.reduce((s, e) => s + (e.protein || 0), 0) * 10) / 10;
  const carbs = Math.round(entries.reduce((s, e) => s + (e.carbs || 0), 0) * 10) / 10;
  const fat = Math.round(entries.reduce((s, e) => s + (e.fat || 0), 0) * 10) / 10;

  const manual = burn.manualKcal ?? null;
  const googleTotal = burn.googleTotalKcal ?? null;
  const projected = manual == null && googleTotal != null ? projectedBurn(burn, day.date, settings) : null;
  const fromProfile = manual == null && googleTotal == null ? profileBurn(settings)?.total ?? null : null;

  const burned = manual ?? projected?.total ?? googleTotal ?? fromProfile;
  const source = manual != null
    ? "manual"
    : googleTotal != null
      ? "google"
      : fromProfile != null
        ? "profile"
        : null;

  const goal = settings?.deficitGoal ?? 700;
  const budget = burned != null ? Math.max(0, Math.round(burned - goal)) : null;
  const remaining = budget != null ? Math.round(budget - consumed) : null;
  const deficit = burned != null ? Math.round(burned - consumed) : null;

  const macroGoals = computeMacroGoals(settings, budget);

  return {
    consumed,
    protein,
    carbs,
    fat,
    burned: burned != null ? Math.round(burned) : null,
    burnedSoFar: googleTotal != null ? Math.round(googleTotal) : null,
    activeKcal: burn.googleActiveKcal != null ? Math.round(burn.googleActiveKcal) : null,
    estimated: projected != null || source === "profile",
    source,
    goal,
    budget,
    remaining,
    deficit,
    macroGoals,
  };
}

export function computeMacroGoals(settings, budgetKcal) {
  if (settings?.macroMode === "custom" && settings.proteinGoal && settings.carbsGoal != null && settings.fatGoal) {
    return {
      protein: settings.proteinGoal,
      carbs: settings.carbsGoal,
      fat: settings.fatGoal,
    };
  }
  const refKcal = budgetKcal && budgetKcal > 800 ? budgetKcal : 1800;
  const weight = settings?.weight;
  const protein = weight ? Math.round(weight * 1.6) : Math.round((refKcal * 0.25) / 4);
  const fat = Math.round((refKcal * 0.28) / 9);
  const carbs = Math.max(30, Math.round((refKcal - protein * 4 - fat * 9) / 4));
  return { protein, carbs, fat };
}
