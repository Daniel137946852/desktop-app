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
| `vite-plugin-desktop.js` | plugin Vite, actif pour le build Tauri seulement : retire les liens Google Fonts de la page et embarque la police Inter (`@fontsource-variable/inter`) |

Les ponts ne dépendent que de `#audio-player`, `#video-player`, `#prev-btn`,
`#next-btn`, du bouton `.play-pause-btn`, de `navigator.mediaSession` et du
titre de la page. Si Monochrome change l'un de ces points, c'est ici qu'il
faut adapter.
