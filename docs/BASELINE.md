# État de base (v2.0.18) et checklist de test

## Sauvegarde

`git` n'était pas installé sur la machine au moment de l'étape 1 : la sauvegarde
est donc une archive zip de **tout le projet avant la moindre modification**.

- Archive : `.baseline/desktop-app-v2.0.18-baseline.zip` (ignorée par git)
- 276 fichiers vérifiés un par un (aucun manquant).
- Pour retrouver un fichier d'origine : ouvrir le zip et copier le fichier voulu.

Dès que git est disponible : `git init`, commit de l'état actuel, puis un tag
`v2.0.18-baseline` sur le commit correspondant au contenu du zip si besoin.

## Mesures statiques de départ

| Élément | Taille |
|---|---|
| `js/` | 108 fichiers, 2 791 519 octets |
| `index.html` | 419 230 octets (6 876 lignes) |
| `styles.css` | 251 854 octets (12 038 lignes) |
| `public/` | 56 fichiers, 1 597 864 octets |
| `assets/` | 7 fichiers, 1 207 325 octets |
| `src-tauri/src/` | 2 fichiers (`lib.rs` 11 283 + `main.rs` 192 octets) |
| `package.json` | 46 dépendances + 24 de développement |
| plus gros JS | `ui.js` 373 Ko, `settings.js` 324 Ko, `app.js` 146 Ko, `player.js` 138 Ko, `api.js` 136 Ko |

## Mesures à faire (impossibles sans outils)

Bun, Node et Rust ne sont pas installés ici, donc **rien n'a été compilé**.
À relever sur une machine équipée, **avant** puis **après** les optimisations :

- [ ] Taille de l'installeur (`.msi` / `.exe`) et de l'exe installé
- [ ] Taille du JS produit par `bun run build` (`dist/assets/*.js`), détail via `vite-bundle-visualizer`
- [ ] Temps entre le clic sur l'icône et l'affichage de l'accueil
- [ ] Mémoire (Gestionnaire des tâches) à l'accueil, puis après 10 minutes de lecture

## Checklist de test (à refaire après chaque étape)

**Démarrage**
- [ ] L'app s'ouvre en plein écran, l'accueil s'affiche
- [ ] Le menu de la zone de notification (tray) apparaît

**Lecture**
- [ ] Lire un morceau, pause, reprise
- [ ] Morceau suivant / précédent, barre de progression
- [ ] Lecture continue quand la fenêtre est réduite
- [ ] La file d'attente est retrouvée après fermeture et relance

**Navigation**
- [ ] Recherche
- [ ] Page album, artiste, playlist
- [ ] Paroles, visualiseur

**Compte**
- [ ] Connexion Google / GitHub / Discord (la popup s'ouvre, le compte est lié)
- [ ] Une popup qui échoue ne fait pas planter l'app

**Téléchargement**
- [ ] Télécharger un morceau (fichier lisible, métadonnées présentes)

**Tray**
- [ ] « Disable / Enable Discord RPC » change bien le texte
- [ ] « No update ready » est grisé quand il n'y a pas de mise à jour
- [ ] « Quit » ferme l'app

**Mise à jour (build release uniquement)**
- [ ] Publier une version plus récente → après quelques instants l'entrée
      « Install update vX.Y.Z and restart » devient cliquable
- [ ] **La musique en cours n'est pas coupée** tant qu'on ne clique pas
- [ ] Le clic installe, relance l'app, la nouvelle version s'affiche

## Changements des étapes 1–2

| Fichier | Changement |
|---|---|
| `.github/workflows/release.yml`, `release2.yml` | déplacés vers `.github/archive/` (recopiables si besoin) |
| `.github/workflows/release3.yml` | ajout de `concurrency` : une seule release à la fois |
| `.gitignore` | `bun.lock` n'est plus ignoré ; `.baseline/` l'est |
| `src-tauri/src/lib.rs` | plus de `unwrap()` pouvant faire planter (popup, tray, verrous) ; mise à jour déléguée à `updater.rs` |
| `src-tauri/src/updater.rs` | nouveau : téléchargement en arrière-plan, installation au clic |
| `.github/workflows/check.yml` | nouveau : vérifie que tout compile, sans rien publier (voir ci-dessous) |

## Vérifier que ça compile, sans rien installer sur le PC

Le workflow `.github/workflows/check.yml` fait compiler le projet par GitHub :

- **Rust** sur Linux et sur Windows (debug, puis release, puis clippy à titre informatif)
- **Interface** : `bun install --frozen-lockfile` puis `bun run build`

Il ne publie rien, ne crée pas de release et ne modifie aucun fichier.

1. Mettre les fichiers modifiés sur le dépôt GitHub (liste dans la réponse de l'étape 2).
2. Onglet **Actions** → **Check** → **Run workflow**. Il se lance aussi tout seul
   à chaque push sur `main`. Le bouton « Run workflow » n'apparaît qu'une fois
   `check.yml` présent sur la branche principale.
3. Coches vertes = ça compile. En cas d'échec : ouvrir le job rouge et copier
   le message d'erreur pour le faire corriger.

Ce workflow ne remplace pas la checklist de test ci-dessus : il prouve que ça
compile, pas que l'app fonctionne.
