# desktop/

Scripts propres à l'application desktop. Ils sont intégrés au binaire Tauri
(`include_str!` dans `src-tauri/src/lib.rs`) puis injectés dans la fenêtre
principale. Ils ne modifient pas le code de l'application web.

**Ce dossier n'est pas touché par la synchronisation avec le dépôt
`monochrome-music/monochrome`** (`release3.yml` ne remplace que `js/`,
`images/`, `assets/`, `public/`, `index.html`, `styles.css` et `vite-plugin-*`).
Le code desktop doit donc rester ici, jamais dans ces dossiers.

| Fichier | Rôle |
|---|---|
| `discord-bridge.js` | observe la lecture et envoie le morceau en cours à Rust pour Discord Rich Presence |

Le pont ne dépend que de `#audio-player`, `#video-player`, de
`navigator.mediaSession` et du titre de la page. Si Monochrome change l'un de
ces points, c'est ici qu'il faut adapter.
