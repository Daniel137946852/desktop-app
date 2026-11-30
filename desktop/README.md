# desktop/

Code propre à l'application desktop. Les scripts `*-bridge.js` sont intégrés au
binaire Tauri (`include_str!` dans `src-tauri/src/lib.rs`) puis injectés dans la
fenêtre principale ; ils ne modifient pas le code de l'application web.
`vite-plugin-desktop.js` agit, lui, au moment du build.

**Ce dossier n'est pas touché par la synchronisation avec le dépôt
`monochrome-music/monochrome`** (`release3.yml` ne remplace que `js/`,
`images/`, `assets/`, `public/`, `index.html`, `styles.css` et `vite-plugin-*`).
Le code desktop doit donc rester ici, jamais dans ces dossiers.

| Fichier | Rôle |
|---|---|
| `discord-bridge.js` | observe la lecture et envoie le morceau en cours à Rust pour Discord Rich Presence |
| `media-bridge.js` | donne à Rust les commandes de lecture (lecture/pause, suivant, précédent) pour le menu du tray et les touches multimédia, et lui signale le morceau en cours |
| `auth-bridge.js` | connexion Google / GitHub / Discord par le navigateur du système : transforme la requête de connexion en connexion « native » (comme l'app mobile) et enregistre le jeton au retour par `monochrome://auth-callback` |
| `vite-plugin-desktop.js` | plugin Vite, actif pour le build Tauri seulement : retire les liens Google Fonts de la page et embarque la police Inter (`@fontsource-variable/inter`) |

Les ponts ne dépendent que de `#audio-player`, `#video-player`, `#prev-btn`,
`#next-btn`, du bouton `.play-pause-btn`, de `navigator.mediaSession`, du
titre de la page, de la clé `monochrome-auth-token` du `localStorage` et de la
requête `POST .../api/auth/sign-in/social`. Si Monochrome change l'un de ces
points, c'est ici qu'il faut adapter.
