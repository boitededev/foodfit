const CACHE_PREFIX = "fitfood:v2:cache:";
const QUEUE_KEY = "fitfood:v2:queue";

let onSyncChange = () => {};
export function setSyncListener(fn) {
  onSyncChange = fn;
}

export function setSyncState(state, label) {
  onSyncChange(state, label);
}

export function cacheGet(key) {
  try {
    return JSON.parse(localStorage.getItem(CACHE_PREFIX + key));
  } catch {
    return null;
  }
}

export function cacheSet(key, val) {
  try {
    localStorage.setItem(CACHE_PREFIX + key, JSON.stringify(val));
  } catch {}
}

function loadQueue() {
  try {
    return JSON.parse(localStorage.getItem(QUEUE_KEY)) ?? [];
  } catch {
    return [];
  }
}

function saveQueue(q) {
  try {
    localStorage.setItem(QUEUE_KEY, JSON.stringify(q));
  } catch {}
}

export async function req(url, opts = {}) {
  const init = {
    headers: { Accept: "application/json", ...(opts.body ? { "Content-Type": "application/json" } : {}) },
    ...opts,
  };
  const res = await fetch(url, init);
  const text = await res.text();
  let data = {};
  try {
    data = text ? JSON.parse(text) : {};
  } catch {}
  if (!res.ok) {
    const err = new Error(data.error || `Erreur ${res.status}`);
    err.status = res.status;
    throw err;
  }
  return data;
}

export async function mutate(url, method, body) {
  setSyncState("syncing", "Synchro…");
  try {
    const res = await req(url, {
      method,
      body: body != null ? JSON.stringify(body) : undefined,
    });
    setSyncState("synced", "Synchronisé");
    return { ok: true, data: res };
  } catch (err) {
    if (!navigator.onLine || err.status == null) {
      const q = loadQueue();
      q.push({ url, method, body, at: Date.now() });
      saveQueue(q);
      setSyncState("offline", `Hors ligne (${q.length})`);
      return { ok: false, queued: true };
    }
    setSyncState("synced", "Synchronisé");
    throw err;
  }
}

export async function flushQueue() {
  const q = loadQueue();
  if (q.length === 0) {
    if (navigator.onLine) setSyncState("synced", "Synchronisé");
    return false;
  }
  if (!navigator.onLine) {
    setSyncState("offline", `Hors ligne (${q.length})`);
    return false;
  }
  setSyncState("syncing", "Synchro…");
  const rest = [];
  let flushed = false;
  for (let i = 0; i < q.length; i++) {
    const item = q[i];
    try {
      await req(item.url, {
        method: item.method,
        body: item.body != null ? JSON.stringify(item.body) : undefined,
      });
      flushed = true;
    } catch (err) {
      if (err.status == null) {
        rest.push(...q.slice(i));
        break;
      }
      // 4xx définitif : on ignore l'élément corrompu
    }
  }
  saveQueue(rest);
  if (rest.length > 0) {
    setSyncState("offline", `Hors ligne (${rest.length})`);
  } else {
    setSyncState("synced", "Synchronisé");
  }
  return flushed;
}

export const api = {
  me: () => req("/api/me"),
  getDay: (date) => req(`/api/day/${date}`),
  addEntry: (payload) => mutate("/api/entries", "POST", payload),
  updateEntry: (id, patch) => mutate(`/api/entries/${encodeURIComponent(id)}`, "PATCH", patch),
  deleteEntry: (id) => mutate(`/api/entries/${encodeURIComponent(id)}`, "DELETE"),
  copyMeal: (payload) => mutate("/api/meals/copy", "POST", payload),
  setManualBurn: (date, manualKcal) => mutate(`/api/day/${date}/burn`, "PUT", { manualKcal }),
  fetchGoogleCalories: (date) => req(`/api/health/calories?date=${date}`),
  saveSettings: (settings) => mutate("/api/settings", "PUT", settings),
  getTrends: (days, end) => req(`/api/trends?days=${days}&end=${end}`),
  upsertWeight: (date, weightKg, note = "") => mutate(`/api/weights/${date}`, "PUT", { weightKg, note }),
  deleteWeight: (date) => mutate(`/api/weights/${date}`, "DELETE"),
  searchFoods: (q, off = true, signal) =>
    req(`/api/foods/search?q=${encodeURIComponent(q)}&off=${off ? "1" : "0"}`, { signal }),
  foodByEan: (ean) => req(`/api/foods/ean/${encodeURIComponent(ean)}`),
  savedFoods: () => req("/api/foods/saved"),
  toggleFavorite: (item) => req("/api/foods/favorites/toggle", { method: "POST", body: JSON.stringify(item) }),
  createCustomFood: (payload) => req("/api/foods/custom", { method: "POST", body: JSON.stringify(payload) }),
  deleteCustomFood: (id) => req(`/api/foods/custom/${encodeURIComponent(id)}`, { method: "DELETE" }),
  importV1: (payload) => req("/api/import/v1", { method: "POST", body: JSON.stringify(payload) }),
  exportData: () => req("/api/export"),
  logout: () => req("/auth/logout", { method: "POST" }),
};
