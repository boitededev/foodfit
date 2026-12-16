# FitFood v2 (Rust)

PWA mobile-first de suivi calorique, macros et déficit, synchronisée entre tous tes appareils.

## Nouveautés de la v2

- **Backend Rust** (`axum` + `tokio` + `rusqlite` embarqué) compilé en un binaire unique léger avec tous les assets PWA embarqués (`rust-embed`).
- **Synchro multi-appareils temps réel** : base SQLite par compte Google (`data/fitfood.db`), file d'attente hors ligne côté PWA et import automatique de l'ancien `localStorage` v1.
- **Recherche alimentaire anti-502** :
  - **Base française Ciqual intégrée** (~130+ aliments courants, réponse à 0 ms, fonctionne hors ligne)
  - **Open Food Facts Search-a-licious** (`search.openfoodfacts.org`, Elasticsearch rapide) avec fallback API v2 + cache persistant SQLite (24h recherche, 30j codes-barres)
  - **Aliments personnalisés, favoris, récents, saisie rapide et scan code-barre**
- **UX/UI mobile-first** : anneau de budget calorique + barres macros (P / G / L), 4 repas directement accessibles avec `+` et *Copier hier*, bottom-sheet fluide d'ajout et d'édition, onglet **Tendances** (7j / 30j + suivi du poids), onglet **Réglages** (profil Mifflin-St Jeor, objectifs, thème clair/sombre, couleurs, export JSON).
- **Compatibilité v1 préservée** : même `.env`, même format de cookie `fitfood_session` (`data/session_secret`), mêmes comptes/jetons Google Health (`data/users/<sub >.json`), même `compose.yml` (`read_only: true`).

## Déployer / Mettre à jour (Docker)

```sh
docker compose up -d --build
```

## Développement local (avec Rust)

```sh
cp .env.example .env
cargo run
```

Ouvrir http://localhost:8090.

Tests :

```sh
cargo test
```

## Structure

| Chemin | Rôle |
|---|---|
| `src/main.rs` | Point d'entrée, configuration, serveur Axum et arrêt propre |
| `src/server.rs` | Routes REST, OAuth Google, assets embarqués (`rust-embed`) |
| `src/db.rs` | Base SQLite (`fitfood.db`), entrées, macros, dépenses, poids, favoris, cache OFF |
| `src/food.rs` | Moteur de recherche multi-niveaux anti-502 (perso + favoris + Ciqual + cache + OFF) |
| `src/ciqual.rs` | Base nutritionnelle française embarquée (ANSES Ciqual) |
| `src/google_health.rs` | OAuth Google, jetons par compte (`data/users/`), lecture Google Health v4 |
| `src/session.rs` | Cookies signés HMAC-SHA256 et liste `ALLOWED_EMAILS` |
| `static/` | PWA v2 (HTML, CSS, ES modules sans build, Service Worker, polices, icônes) |
| `Dockerfile`, `compose.yml` | Build multi-stage Rust → distroless, prêt pour le réseau Docker `tunnel` |
