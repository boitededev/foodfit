# FitFood

PWA de suivi calorique :

- **Aliments** : recherche par code-barre (saisi ou scanné avec la caméra) ou par nom, via l'API [Open Food Facts](https://world.openfoodfacts.org). Les kcal/100 g sont converties selon la quantité saisie.
- **Dépense** : calories totales et actives du jour lues sur l'[API Google Health](https://developers.google.com/health) (qui remplace Google Fit et l'API Web Fitbit, coupée le 2 novembre 2026). Sans Google, la dépense peut être saisie à la main.
- **Bilan** : déficit réel (dépensé − consommé) comparé à l'objectif de déficit (700 kcal par défaut, modifiable), et ce qu'il reste à manger pour le tenir.

Le journal et les réglages sont stockés dans le navigateur (localStorage). L'appli fonctionne hors ligne : seules la recherche de produits et la lecture Google demandent du réseau.

## Lancer

```sh
cp .env.example .env   # puis remplir (voir ci-dessous)
air                    # ou : go run ./cmd/fitfood
```

Ouvrir http://localhost:8090.

## HTTPS en local

Un certificat auto-signé pour `localhost` se génère avec :

```sh
mkdir -p certs && openssl req -x509 -newkey rsa:2048 -nodes -days 825 \
  -keyout certs/localhost-key.pem -out certs/localhost.pem \
  -subj "/CN=localhost" -addext "subjectAltName=DNS:localhost,IP:127.0.0.1"
```

Avec `TLS_CERT` et `TLS_KEY` renseignés dans `.env`, le serveur passe en HTTPS. Le navigateur affiche un avertissement la première fois : il faut l'accepter.
Chrome refuse d'enregistrer le service worker avec un certificat auto-signé, donc le mode hors ligne n'y est pas actif. Pour un certificat de confiance, utiliser [mkcert](https://github.com/FiloSottile/mkcert) ou un tunnel HTTPS.

## Configurer Google Health

1. Dans la [Google Cloud Console](https://console.cloud.google.com), créer un projet et activer **Google Health API**.
2. Écran de consentement OAuth : type « Externe », mode test, ajouter **chaque compte Google qui utilisera l'appli** comme utilisateur test.
   Sur la page *Data Access*, ajouter les scopes `openid`, `email`, `profile` et `https://www.googleapis.com/auth/googlehealth.activity_and_fitness.readonly`.
3. Créer un identifiant OAuth de type **Application Web** avec l'URI de redirection
   `https://localhost:8090/auth/google/callback` (ou l'URL publique, en HTTPS).
4. Copier l'ID client et le secret dans `.env`, ainsi que les adresses autorisées dans `ALLOWED_EMAILS`, puis relancer le serveur.

### Comptes

Un seul identifiant OAuth sert pour tous les comptes. Chaque personne touche « Se connecter avec Google » sur son téléphone : l'appli récupère son identité et son jeton Google Health.

- Jetons : un fichier par compte dans `data/users/<identifiant Google>.json`.
- Session : cookie signé valable un an (secret dans `SESSION_SECRET` ou `data/session_secret`).
- `ALLOWED_EMAILS` limite l'accès aux adresses listées. Les autres sont refusées et leur jeton révoqué.
- Journal, profil et couleur restent dans le navigateur de chaque téléphone.

En mode test, Google fait expirer le refresh token au bout de 7 jours : le bilan propose alors « Reconnecter Google Health ».

## Héberger sur un serveur (derrière un tunnel)

Le tunnel (Cloudflare Tunnel, Tailscale Funnel…) fournit le HTTPS. FitFood écoute en HTTP sur `127.0.0.1` et n'est joignable que par lui.
Les fichiers sont dans `deploy/`.

Une fois, sur le serveur :

```sh
sudo useradd --system --home /opt/fitfood --shell /usr/sbin/nologin fitfood
sudo mkdir -p /opt/fitfood/data && sudo chown -R fitfood:fitfood /opt/fitfood
sudo chown "$USER" /opt/fitfood   # pour que rsync puisse écrire (data/ reste à fitfood)
# Copier deploy/env.production.example en /opt/fitfood/.env et le remplir :
sudo chown fitfood:fitfood /opt/fitfood/.env && sudo chmod 600 /opt/fitfood/.env
sudo cp fitfood.service /etc/systemd/system/ && sudo systemctl daemon-reload && sudo systemctl enable fitfood
```

Tunnel : faire pointer le nom de domaine vers `http://127.0.0.1:8090`. Avec cloudflared, dans `config.yml` :

```yaml
ingress:
  - hostname: fitfood.exemple.fr
    service: http://127.0.0.1:8090
  - service: http_status:404
```

Google Cloud Console : ajouter `https://fitfood.exemple.fr/auth/google/callback` aux URI de redirection autorisées de l'identifiant OAuth (garder celle de localhost pour le développement).

Puis, à chaque mise à jour, depuis le poste de développement :

```sh
SERVER=utilisateur@ip ./deploy/deploy.sh          # GOARCH=arm64 pour une instance ARM
```

Le script s'arrête si `go vet` ou les tests échouent, compile pour Linux et envoie le binaire seul : la page et les fichiers statiques y sont embarqués. Il ne touche ni à `.env` ni à `data/`.
Si le serveur a encore les dossiers `templates/` et `static/` d'une version précédente, ils ne servent plus et peuvent être supprimés.
Pour garder les connexions existantes, copier une fois `data/users/` et `data/session_secret` dans `/opt/fitfood/data/`, sinon chacun se reconnecte.
Penser à incrémenter `VERSION` dans `internal/web/static/sw.js` quand les fichiers de l'appli changent, pour que les téléphones prennent la nouvelle version.

## Installer sur téléphone

Le service worker exige HTTPS (sauf sur `localhost`). Pour tester sur téléphone, exposer le serveur en HTTPS (reverse proxy, tunnel…) et mettre l'URL HTTPS correspondante dans `GOOGLE_REDIRECT_URL` et dans la console Google.
Le scan caméra utilise `BarcodeDetector` (Chrome/Android). Sur les autres navigateurs le bouton est masqué et le code se saisit à la main.

## Structure

| Chemin | Rôle |
|---|---|
| `cmd/fitfood/` | Point d'entrée : lecture du `.env`, configuration, serveur HTTP et arrêt propre |
| `internal/web/` | Routes, handlers JSON, sessions, liste `ALLOWED_EMAILS` |
| `internal/web/templates/`, `internal/web/static/` | Page et fichiers de la PWA, embarqués dans le binaire (`go:embed`) |
| `internal/off/` | Client Open Food Facts (`/api/food/ean/{ean}`, `/api/food/search?q=`) |
| `internal/googlehealth/` | OAuth Google, jetons par compte, lecture des calories (`/api/health/calories?date=AAAA-MM-JJ`) |
| `internal/web/static/js/store.js` | Journal, objectif et calcul du bilan (localStorage) |
| `internal/web/static/js/controller/*` | Contrôleurs Stimulus (bilan/journal, ajout d'aliment, thème) |
| `deploy/` | Script de déploiement, unité systemd, exemple de `.env` de production |

Tests : `go test ./...`
