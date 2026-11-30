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

**Popups et CSP (étape 8)**
- [ ] Un lien externe de l'app (GitHub dans « À propos », Ko-fi, un lien d'album vers AOTY) s'ouvre dans le **navigateur du système**, sans fenêtre intégrée
- [ ] Clic droit sur un album > « Open in new tab » : une fenêtre de l'app s'ouvre sur cet album
- [ ] Réglages > Last.fm (ou Libre.fm) > Connect : la fenêtre de connexion s'ouvre sur la page du service, comme avant
- [ ] Aucun message `Refused to ...` dans la console au démarrage (voir docs/SECURITE.md pour l'ouvrir)
- [ ] Pochettes, lecture, paroles, visualiseur (butterchurn), égaliseur : tout s'affiche
- [ ] Thème personnalisé (réglages d'apparence) : les couleurs s'appliquent, y compris après relance
- [ ] Police par URL (réglages d'apparence) : la police s'applique
- [ ] Conversion audio / téléchargement avec conversion (ffmpeg) : fonctionne
- [ ] Salon d'écoute : un lien YouTube s'affiche en lecteur intégré, un GIF Tenor s'affiche
- [ ] Un site tiers ne peut plus charger de script dans l'app : dans la console, `document.head.append(Object.assign(document.createElement('script'),{src:'https://example.com/x.js'}))` donne un message `Refused to load the script`

**Connexion par le navigateur (étape 7)**
- [ ] « Connect with Google » : le navigateur du système s'ouvre sur la page de Google (aucune fenêtre intégrée)
- [ ] Après la connexion, le navigateur propose d'ouvrir Monochrome Desktop ; l'app revient au premier plan, se recharge et affiche « Signed in as … »
- [ ] Idem avec GitHub et Discord
- [ ] La bibliothèque (playlists, favoris) se synchronise après la connexion
- [ ] Se déconnecter puis se reconnecter fonctionne
- [ ] Coller `monochrome://auth-callback?secret=test` dans le navigateur **sans** avoir cliqué sur « Connect » : l'app ne se connecte pas (lien ignoré)
- [ ] App fermée pendant la connexion : le lien relance l'app mais ne connecte pas (voulu, il suffit de recommencer)
- [ ] Case « Sign in via system browser » décochée : l'ancien comportement revient
- [ ] En cas d'échec : message « Login failed » lisible, sans app bloquée

**Interface et polices (étape 6)**
- [ ] L'interface s'affiche en Inter dès le premier affichage, y compris **sans réseau** (couper le Wi-Fi avant de lancer)
- [ ] Aucune requête vers `fonts.googleapis.com` ni `fonts.gstatic.com` au démarrage
- [ ] Texte japonais, chinois, coréen, arabe, hébreu, thaï : affiché avec une police du système, sans carrés vides
- [ ] Choisir une police Google dans les réglages d'apparence fonctionne toujours (réseau requis)
- [ ] Les graisses (normal, moyen, semi-gras, gras) sont bien distinctes

**Tray et lecture (étape 5)**
- [ ] Clic droit sur l'icône : morceau en cours, Play/Pause, Previous, Next, Show/Hide, trois cases (Discord, Close to tray, Media keys), mise à jour, Quit
- [ ] Clic gauche sur l'icône : la fenêtre revient au premier plan
- [ ] Play/Pause, Previous et Next du menu agissent sur la lecture ; le libellé passe de « Play » à « Pause » selon l'état
- [ ] Le morceau en cours (menu et infobulle de l'icône) suit les changements de morceau ; « Nothing playing » quand rien n'est chargé
- [ ] Croix de la fenêtre : la fenêtre disparaît, la musique continue, l'icône reste. « Show / Hide » ou clic gauche la ramène
- [ ] Case « Close to tray » décochée : la croix quitte vraiment l'app
- [ ] Touches multimédia du clavier (lecture/pause, suivant, précédent) pendant qu'un morceau est chargé : **une seule action par appui** (pas de double déclenchement), même fenêtre cachée ou autre appli au premier plan
- [ ] Avant d'avoir lancé un morceau, les touches multimédia restent à l'autre appli (navigateur, autre lecteur)
- [ ] Case « Media keys » décochée : Monochrome ne réagit plus aux touches
- [ ] « Quit » : l'app se ferme ; relancer : la file d'attente est retrouvée
- [ ] Les trois cases gardent leur état après relance

**Fenêtre (étape 4)**
- [ ] Au lancement : pas de flash blanc, la fenêtre apparaît directement sombre
- [ ] Premier lancement : plein écran. Redimensionner ou déplacer, fermer, relancer : même taille et même position
- [ ] Fermer en étant agrandi, relancer : la fenêtre est de nouveau agrandie
- [ ] Débrancher l'écran où la fenêtre était, relancer : elle apparaît quand même sur un écran visible
- [ ] Lancer l'app une 2e fois (icône, ou menu Démarrer) : aucune 2e fenêtre, la première revient au premier plan, même si elle était réduite
- [ ] Impossible de réduire la fenêtre sous 400×500
- [ ] Les popups de connexion (Google, GitHub, Discord) s'ouvrent toujours et ne polluent pas la mémorisation

**Discord (Discord doit être lancé)**
- [ ] Lire un morceau : « Écoute » avec titre, artiste, pochette et barre de progression
- [ ] Avancer dans le morceau : la barre de progression suit
- [ ] Pause : l'activité passe en « Paused » (sans barre), puis disparaît après 5 minutes
- [ ] Changer de morceau : titre et pochette suivent
- [ ] « Disable Discord RPC » efface la présence ; relancer l'app : le réglage est resté
- [ ] Lancer Discord **après** l'app, ou le redémarrer pendant la lecture : la présence revient seule (jusqu'à 1 minute)
- [ ] L'app ne gèle jamais, même si Discord est fermé
- [ ] Le bouton « Listen on Monochrome » est visible (depuis le compte d'un ami : Discord ne l'affiche pas à soi-même)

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

## Changements de l'étape 8 (popups et CSP)

| Fichier | Changement |
|---|---|
| `src-tauri/src/popups.rs` | nouveau : règle des fenêtres demandées par la page (`about:blank` et pages de l'app dans l'app, autres sites `http(s)` dans le navigateur du système, le reste refusé), avec ses tests |
| `src-tauri/src/lib.rs` | `on_new_window` applique cette règle |
| `src-tauri/tauri.conf.json` | CSP (avant : `null`), `devCsp` à `null`, injection de jeton désactivée pour `style-src` |
| `.github/workflows/check.yml` | lance `cargo test` |
| `docs/SECURITE.md` | nouveau : le détail de chaque choix, et ce que la CSP ne couvre pas |

**Ce que je n'ai pas pu vérifier :** le comportement de la CSP à l'exécution. Elle ne se juge qu'en lançant l'app, et `tracks.monochrome.st` était hors service au moment de l'écriture : les parcours réseau (recherche, lecture) n'ont donc pas pu être essayés avec elle. La checklist « Popups et CSP » ci-dessus est à passer sur l'exe de test.

## Changements de l'étape 7 (connexion par le navigateur)

| Fichier | Changement |
|---|---|
| `src-tauri/src/auth.rs` | nouveau : ouvre l'adresse de connexion du fournisseur dans le navigateur du système, reçoit le lien `monochrome://auth-callback?...` au retour et le transmet à la page. Le lien n'est accepté que si une connexion a été lancée depuis l'app il y a moins de 10 minutes, et une seule fois (sans cela, une page web pourrait connecter l'app au compte d'un tiers) |
| `desktop/auth-bridge.js` | nouveau : transforme la requête de connexion en connexion « native » (le mécanisme de l'app mobile de Monochrome, côté serveur `/api/native/oauth/callback`), puis enregistre le jeton reçu et recharge la page |
| `src-tauri/tauri.conf.json` | déclare le protocole `monochrome://` (le programme d'installation l'enregistre) |
| `src-tauri/Cargo.toml` | plugin `deep-link`, et fonction `deep-link` du plugin `single-instance` |
| `src-tauri/src/tray.rs`, `settings.rs`, `lib.rs` | case « Sign in via system browser » dans le menu du tray (cochée par défaut, mémorisée), branchement du tout |

**Ce que je n'ai pas pu vérifier :** que le serveur d'authentification (`auth.monochrome.st`) accepte ce retour pour l'application de bureau. C'est le mécanisme de l'app mobile, qui ne dépend pas du client, mais je n'ai aucun accès au serveur. Si la connexion échoue avec « Login failed », décocher « Sign in via system browser » dans le tray rétablit l'ancien comportement. Le protocole `monochrome://` est enregistré par le programme d'installation, et aussi par l'app elle-même à chaque lancement (pour l'utilisateur courant, sous Windows et Linux) : une version portable, un simple `.exe`, reçoit donc elle aussi le retour de la connexion. Il pointe vers l'exécutable en cours, même déplacé.

## Changements de l'étape 6 (interface et polices)

| Fichier | Changement |
|---|---|
| `desktop/vite-plugin-desktop.js` | nouveau, actif pour le build Tauri seulement : retire de la page les liens Google Fonts (Inter et les 23 familles Noto Sans), embarque la police Inter (variable, 7 sous-ensembles, environ 220 Ko, chargés à la demande selon les caractères affichés) et sa licence (`dist/licenses/Inter-OFL.txt`) |
| `vite.config.js` | plugin React retiré (le projet ne contient aucun fichier JSX), plugin desktop ajouté, `reportCompressedSize: false` |
| `package.json`, `bun.lock` | ajout de `@fontsource-variable/inter` 5.3.0 ; le lock a été complété à la main (paquet sans dépendance) et `--frozen-lockfile` dans le Check le vérifie |
| `.github/workflows/check.yml` | vérifie qu'il ne reste aucun lien Google Fonts dans `dist/index.html`, que les polices sont embarquées, et affiche leur poids et celui de `dist/` |

Mesuré par le Check : 7 fichiers Inter pour 224 Ko au total ; `dist/` pèse 17 Mo (les polices en sont une petite part).

Effet : plus aucune requête vers Google au lancement, texte en Inter même sans réseau, et une feuille de style Noto de plusieurs centaines de règles en moins à analyser. Les caractères non latins passent par les polices du système (la pile de `styles.css` les prévoit). Choisir une police Google dans les réglages continue de fonctionner (réseau requis).

Volontairement laissé de côté, et pourquoi :
- **Découpage du code (`manualChunks`)** : les bibliothèques lourdes (shaka, hls.js, butterchurn) sont importées statiquement par `js/`, fichiers que la CI écrase. Les regrouper autrement ne change rien au démarrage depuis des fichiers locaux ; le vrai gain serait de les charger à la demande, ce qui demande de modifier `js/`.
- **Cible du build (`build.target`)** : la valeur par défaut de Vite correspond déjà aux moteurs récents ; l'abaisser alourdirait le code pour rien (WebView2 est mis à jour en continu).
- **Retrait de dépendances inutiles** (`npm`, `react`, `react-dom`, `cookie-session`, Capacitor Android/iOS) : sans effet sur l'app, le build n'embarque pas ce qui n'est pas importé. Cela ne ferait gagner que du temps d'installation en CI et demande un `bun.lock` régénéré par bun lui-même, que je ne peux pas produire ici.
- **Fichiers pour le site web dans `dist/`** (`robots.txt`, `sitemap.xml`, balises SEO) : quelques Ko, pas de risque pris pour si peu.

## Changements de l'étape 5 (tray et lecture)

| Fichier | Changement |
|---|---|
| `src-tauri/src/tray.rs` | nouveau : menu complet (morceau en cours, lecture/pause, précédent, suivant, afficher/masquer, 3 cases à cocher, mise à jour, quitter), clic gauche pour ramener la fenêtre, infobulle avec le morceau ; quitter prévient la page avant l'arrêt pour qu'elle écrive la file d'attente et vide l'historique d'écoute |
| `src-tauri/src/media.rs` | nouveau : envoie les commandes de lecture à la page ; touches multimédia du clavier (lecture/pause, suivant, précédent), prises au système **seulement quand un morceau est chargé** pour ne pas voler les touches aux autres applications |
| `src-tauri/src/settings.rs` | nouveau : réglages « Close to tray » et « Media keys », mémorisés dans `desktop-settings.json` |
| `src-tauri/src/lib.rs` | la croix de la fenêtre la cache au lieu de quitter (réglable) ; tray déplacé dans `tray.rs` ; le menu Discord devient une case à cocher |
| `src-tauri/Cargo.toml` | ajout du plugin `global-shortcut` |
| `desktop/media-bridge.js` | nouveau : clique sur les boutons du lecteur sur ordre de Rust, et signale le morceau en cours |

Choix à connaître : « Close to tray » est **activé par défaut** (la croix cache la fenêtre, la musique continue, « Quit » dans le tray ferme vraiment). Décocher la case pour retrouver l'ancien comportement.

## Changements de l'étape 4 (démarrage et fenêtre)

| Fichier | Changement |
|---|---|
| `src-tauri/Cargo.toml` | profil `[profile.release]` (taille minimale, LTO) ; `panic` laissé à `unwind` exprès : une panique dans le thread Discord ou mise à jour ne doit pas tuer l'app ; ajout des plugins `single-instance` et `window-state` |
| `src-tauri/src/lib.rs` | une seule instance (relancer l'app ramène la fenêtre existante) ; taille, position et état agrandi mémorisés ; fenêtre cachée et noire jusqu'à la fin du chargement (plus de flash blanc), avec un filet de sécurité à 8 s ; taille minimale 400×500 |
| `.github/workflows/size.yml` | nouveau : mesure la taille de l'exe avec le profil par défaut de Cargo puis avec le profil optimisé |

**Mesure faite par `size.yml`** (Windows, exe seul sans installeur, même code des deux côtés, interface web embarquée) :

| Profil | Taille de l'exe |
|---|---|
| Défaut de Cargo | 24,55 Mo (25 745 920 octets) |
| Optimisé (`Cargo.toml`) | 20,44 Mo (21 429 248 octets) |
| Gain | −4,12 Mo, soit −16,8 % |

Mesure refaite après l'étape 7 (avec en plus le plugin `deep-link`) : défaut de Cargo 25,27 Mo (26 495 488 octets), optimisé 21,01 Mo (22 026 240 octets), soit −4,26 Mo (−16,9 %).

Mesure refaite après l'étape 5 (avec en plus le plugin `global-shortcut`) :

| Profil | Taille de l'exe |
|---|---|
| Défaut de Cargo | 24,79 Mo (25 992 704 octets) |
| Optimisé (`Cargo.toml`) | 20,62 Mo (21 618 176 octets) |
| Gain | −4,17 Mo, soit −16,8 % |

Reste à mesurer : la taille de l'installeur, le temps de démarrage et la mémoire (voir « Mesures à faire »).

À noter : `src-tauri/Cargo.lock` ne contient pas encore les deux nouveaux plugins. Cargo les ajoute tout seul au premier build (la CI n'utilise pas `--locked`) ; pour figer le fichier, lancer une fois `cargo check` sur une machine équipée et committer le résultat.

## Changements de l'étape 3 (Discord)

| Fichier | Changement |
|---|---|
| `src-tauri/src/discord.rs` | nouveau : thread dédié, connexion à la demande et automatique, bouton au bon format, état « en pause », chemins du socket corrigés (macOS, Linux, Flatpak, Snap), réglage mémorisé |
| `src-tauri/src/lib.rs` | Discord déplacé dans `discord.rs`, script injecté dans la fenêtre, commande `greet` (restée du modèle) supprimée |
| `desktop/discord-bridge.js` | nouveau : observe la lecture et envoie le morceau en cours à Rust |
| `desktop/README.md` | nouveau : explique que ce dossier n'est pas écrasé par la CI |
| `.github/workflows/check.yml` | vérifie aussi la syntaxe de `desktop/*.js` |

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
