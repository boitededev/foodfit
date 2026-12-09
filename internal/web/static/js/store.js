// Stockage local (localStorage) du journal alimentaire et des réglages.
// Tout reste sur l'appareil : l'appli fonctionne hors ligne.
// Chaque modification déclenche l'événement "fitfood:change" sur window.

const KEY = "fitfood:v1";
export const DEFAULT_GOAL = 700;

export const MEALS = [
  { id: "breakfast", label: "Petit-déjeuner" },
  { id: "lunch", label: "Déjeuner" },
  { id: "snack", label: "Collation" },
  { id: "dinner", label: "Dîner" },
];

function load() {
  try {
    return JSON.parse(localStorage.getItem(KEY)) ?? {};
  } catch {
    return {};
  }
}

const state = load();
state.goal ??= DEFAULT_GOAL;
state.days ??= {};

// Date locale au format AAAA-MM-JJ (pas toISOString, qui passe en UTC).
export function isoDate(d) {
  const p = (n) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}

export function parseDate(s) {
  const [y, m, d] = s.split("-").map(Number);
  return new Date(y, m - 1, d);
}

export const today = () => isoDate(new Date());

export function defaultMeal(date = new Date()) {
  const h = date.getHours();
  if (h < 11) return "breakfast";
  if (h < 15) return "lunch";
  if (h < 18) return "snack";
  return "dinner";
}

let current = today();

function emit() {
  window.dispatchEvent(new CustomEvent("fitfood:change"));
}

function save() {
  localStorage.setItem(KEY, JSON.stringify(state));
  emit();
}

function dayData(date) {
  state.days[date] ??= { entries: [] };
  return state.days[date];
}

export const store = {
  get date() {
    return current;
  },
  setDate(date) {
    current = date;
    emit();
  },
  shiftDate(days) {
    const d = parseDate(current);
    d.setDate(d.getDate() + days);
    this.setDate(isoDate(d));
  },

  get goal() {
    return state.goal;
  },
  setGoal(kcal) {
    state.goal = Number.isFinite(kcal) && kcal >= 0 ? Math.round(kcal) : DEFAULT_GOAL;
    save();
  },

  day(date = current) {
    return state.days[date] ?? { entries: [] };
  },

  addEntry(food, grams, meal, date = current) {
    const kcal = Math.round((food.kcal100g * grams) / 100);
    dayData(date).entries.push({
      id: crypto.randomUUID(),
      ean: food.ean,
      name: food.name,
      brand: food.brand ?? "",
      kcal100g: food.kcal100g,
      grams,
      kcal,
      meal,
      at: Date.now(),
    });
    this.rememberFood(food);
    save();
  },
  removeEntry(id, date = current) {
    const d = dayData(date);
    d.entries = d.entries.filter((e) => e.id !== id);
    save();
  },
  // Remet une entrée supprimée (bouton « Annuler » du toast).
  restoreEntry(entry, date = current) {
    const d = dayData(date);
    if (d.entries.some((e) => e.id === entry.id)) return;
    d.entries.push(entry);
    d.entries.sort((a, b) => a.at - b.at);
    save();
  },

  // Profil pour la formule de Mifflin-St Jeor.
  get profile() {
    return state.profile ?? {};
  },
  setProfile(p) {
    const num = (v, min, max) => (Number.isFinite(v) && v >= min && v <= max ? v : null);
    state.profile = {
      weight: num(p.weight, 30, 300),
      height: num(p.height, 120, 230),
      age: num(p.age, 15, 100),
      sex: p.sex === "male" || p.sex === "female" ? p.sex : null,
      activity: [1.2, 1.375, 1.55, 1.725].includes(p.activity) ? p.activity : 1.2,
    };
    save();
  },

  // Dépense saisie à la main (si Google Health n'est pas connecté).
  setManualBurned(kcal, date = current) {
    dayData(date).manualBurned = Number.isFinite(kcal) && kcal > 0 ? Math.round(kcal) : null;
    save();
  },
  // Dernières valeurs Google Health, gardées pour l'affichage hors ligne.
  setGoogle(data, date = current) {
    dayData(date).google = { totalKcal: data.totalKcal, activeKcal: data.activeKcal, fetchedAt: Date.now() };
    save();
  },

  // Aliments récents, pour les ajouter sans refaire la recherche.
  get recentFoods() {
    return state.recent ?? [];
  },
  rememberFood(food) {
    const { ean, name, brand, kcal100g, servingGrams, image } = food;
    const list = (state.recent ?? []).filter((f) => f.ean !== ean);
    list.unshift({ ean, name, brand, kcal100g, servingGrams, image });
    state.recent = list.slice(0, 12);
  },
};

// Métabolisme de base, formule de Mifflin-St Jeor (1990), en kcal par jour :
// 10 × poids (kg) + 6,25 × taille (cm) − 5 × âge + 5 (homme) ou − 161 (femme).
// Renvoie null tant que le profil est incomplet.
export function mifflinStJeor({ weight, height, age, sex } = {}) {
  if (!weight || !height || !age || !sex) return null;
  return Math.round(10 * weight + 6.25 * height - 5 * age + (sex === "male" ? 5 : -161));
}

// Dépense journalière estimée : métabolisme de base × niveau d'activité.
export function profileBurn(profile = store.profile) {
  const bmr = mifflinStJeor(profile);
  return bmr == null ? null : { bmr, total: Math.round(bmr * (profile.activity ?? 1.2)) };
}

// Pour le jour en cours, Google ne compte que ce qui est déjà dépensé :
// à 9 h, le total ne couvre que 9 heures de la journée.
// On ajoute donc ce qui reste à dépenser jusqu'à minuit.
//  - Avec un profil complet : dépense journalière du profil (Mifflin-St Jeor × facteur
//    d'activité choisi) au prorata des heures restantes.
//  - Sans profil : on prolonge la part « repos » mesurée par Google à son rythme actuel.
// Renvoie { total, rest, method } ou null.
function projectedBurn(google, date) {
  if (date !== today() || !google?.fetchedAt) return null;
  const elapsed = (google.fetchedAt - parseDate(date).getTime()) / 86_400_000;
  if (elapsed <= 0 || elapsed >= 1) return null;
  const daily = profileBurn()?.total;
  if (daily != null) {
    const rest = Math.round(daily * (1 - elapsed));
    return { total: Math.round(google.totalKcal) + rest, rest, method: "profile" };
  }
  if (elapsed < 1 / 24) return null; // avant 1 h du matin : trop tôt pour extrapoler
  const active = google.activeKcal ?? 0;
  const resting = google.totalKcal - active;
  if (!(resting > 0)) return null;
  const total = Math.round(active + resting / elapsed);
  return { total, rest: total - Math.round(google.totalKcal), method: "pace" };
}

// Calcul du bilan d'une journée.
export function summary(date = current) {
  const d = store.day(date);
  const consumed = d.entries.reduce((s, e) => s + e.kcal, 0);
  const googleTotal = d.google?.totalKcal ?? null;
  const projected = googleTotal != null ? projectedBurn(d.google, date) : null;
  // Dernier recours : la dépense calculée depuis le profil.
  const fromProfile = googleTotal == null && d.manualBurned == null ? profileBurn()?.total ?? null : null;
  const burned = projected?.total ?? googleTotal ?? d.manualBurned ?? fromProfile;
  const source = googleTotal != null ? "google" : d.manualBurned != null ? "manual" : fromProfile != null ? "profile" : null;
  const goal = store.goal;
  const deficit = burned == null ? null : burned - consumed;
  return {
    consumed,
    burned,
    // Dépense réelle à l'heure de la dernière synchro (≠ burned quand on estime).
    burnedSoFar: googleTotal,
    estimated: projected != null || source === "profile",
    // Comment la fin de journée est estimée : "profile" (Mifflin-St Jeor) ou "pace" (rythme Google).
    projection: projected,
    source,
    active: d.google?.activeKcal ?? null,
    goal,
    deficit,
    // Ce qu'il reste à manger pour tenir l'objectif de déficit.
    remaining: burned == null ? null : burned - goal - consumed,
  };
}
