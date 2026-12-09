me: pwa-app-design
description: Conçoit des interfaces PWA avec un rendu et une ergonomie d'application mobile native (mode standalone, mobile-first, gestes tactiles, esthétique soignée). À utiliser pour tout développement UI/UX d'une PWA.
---

# Règles de Design & Ergonomie PWA

## 1. Ergonomie Native (Anti-"Site Web")

- **Mode Standalone & Safe Areas** : Toujours gérer `env(safe-area-inset-top)` et `env(safe-area-inset-bottom)` pour les encoches et barres système iOS/Android.
- **Navigation mobile** : Privilégier une barre de navigation basse fixe (Bottom Tab Bar, max 4-5 items) plutôt qu'un menu burger classique.
- **Zones tactiles** : Cibles cliquables d'au moins `44x44px` avec un espacement suffisant (`gap-2` minimum). Désactiver le surlignage bleu au tap (`-webkit-tap-highlight-color: transparent`) et bloquer la sélection de texte accidentelle sur les boutons/nav (`select-none`).
- **Comportement du scroll** : Utiliser `overscroll-behavior-y: contain` pour éviter le pull-to-refresh involontaire du navigateur quand une liste interne défile. Préférer des **Bottom Sheets** (tiroirs glissants) aux modales centrées classiques sur mobile.

## 2. Direction Artistique & UI

- **Éviter le rendu générique** : Bannir les palettes violet/bleu par défaut et les cartes surchargées d'ombres portées. Choisir une palette cohérente (1 couleur primaire forte, 1 accent, surfaces neutres contrastées) et une typographie lisible (ex: Plus Jakarta Sans, Inter, Geist).
- **Support Dark Mode natif** : Toujours définir les variables CSS pour le mode clair et sombre, synchronisées avec la balise `<meta name="theme-color">`.
- **Feedback immédiat** : Chaque action utilisateur doit déclencher un retour visuel instantané (états `:active` avec léger `scale(0.97)`, skeleton loaders au lieu de spinners génériques, toasts discrets en haut ou au-dessus de la tab bar).

## 3. Fondations PWA obligatoires

- Vérifier la présence d'un `manifest.webmanifest` complet (`display: "standalone"`, `orientation`, icônes `192x192` et `512x512` dont une `maskable`).
- Prévoir explicitement l'état **Hors-ligne** dans l'UI (indicateur discret de perte de réseau et désactivation propre des actions nécessitant une synchronisation serveur).'
