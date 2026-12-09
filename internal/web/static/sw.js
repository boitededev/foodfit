// Service worker FitFood : appli utilisable hors ligne (journal en localStorage).
// Incrémenter VERSION à chaque changement des fichiers précachés.
const VERSION = "fitfood-v15";
const PRECACHE = [
  "/",
  "/manifest.webmanifest",
  "/static/css/app.css",
  "/static/js/app.js",
  "/static/js/store.js",
  "/static/js/toast.js",
  "/static/js/controller/food_controller.js",
  "/static/js/controller/tracker_controller.js",
  "/static/js/controller/theme_controller.js",
  "/static/icons/icon-192.png",
  "/static/fonts/bricolage-grotesque.woff2",
  "/static/fonts/figtree.woff2",
  "https://cdn.jsdelivr.net/npm/@hotwired/stimulus@3.2.1/dist/stimulus.js",
];

self.addEventListener("install", (event) => {
  event.waitUntil(caches.open(VERSION).then((c) => c.addAll(PRECACHE)).then(() => self.skipWaiting()));
});

self.addEventListener("activate", (event) => {
  event.waitUntil(
    caches
      .keys()
      .then((keys) => Promise.all(keys.filter((k) => k !== VERSION).map((k) => caches.delete(k))))
      .then(() => self.clients.claim()),
  );
});

async function networkFirst(req) {
  const cache = await caches.open(VERSION);
  try {
    const res = await fetch(req);
    if (res.ok) cache.put(req, res.clone());
    return res;
  } catch (err) {
    const hit = await cache.match(req);
    if (hit) return hit;
    throw err;
  }
}

async function staleWhileRevalidate(req) {
  const cache = await caches.open(VERSION);
  const hit = await cache.match(req);
  const update = fetch(req)
    .then((res) => {
      if (res.ok) cache.put(req, res.clone());
      return res;
    })
    .catch(() => hit);
  return hit ?? update;
}

self.addEventListener("fetch", (event) => {
  const req = event.request;
  if (req.method !== "GET") return;
  const url = new URL(req.url);

  // Données Google et OAuth : jamais en cache.
  if (url.pathname.startsWith("/auth/") || url.pathname.startsWith("/api/health/")) return;

  // Fiches produit : réseau d'abord, cache en secours (produits déjà scannés).
  if (url.pathname.startsWith("/api/food/ean/")) {
    event.respondWith(networkFirst(req));
    return;
  }
  if (url.pathname.startsWith("/api/")) return;

  // Page : réseau d'abord, version en cache hors ligne.
  if (req.mode === "navigate") {
    event.respondWith(networkFirst(new Request("/")).catch(() => caches.match("/")));
    return;
  }

  // Fichiers locaux : réseau d'abord (les modifs sont visibles tout de suite).
  if (url.origin === location.origin) {
    event.respondWith(networkFirst(req));
    return;
  }
  // Stimulus sur jsDelivr (version figée) : cache d'abord.
  if (url.hostname === "cdn.jsdelivr.net") {
    event.respondWith(staleWhileRevalidate(req));
  }
});
