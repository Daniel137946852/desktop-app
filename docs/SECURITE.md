# Sécurité de la fenêtre (étape 8)

Deux protections, toutes deux dans `src-tauri/` (jamais dans `js/`, que la CI écrase) :

1. **Les popups** : `src-tauri/src/popups.rs`
2. **La CSP** (Content Security Policy) : `app.security` dans `src-tauri/tauri.conf.json`

## 1. Popups

La page demande une fenêtre avec `window.open(...)` ou un lien `target="_blank"`. Avant, l'app créait toujours une fenêtre intégrée, sans barre d'adresse, quelle que soit l'adresse (même `file://`). Maintenant :

| Adresse demandée | Résultat |
|---|---|
| `about:blank` | fenêtre intégrée |
| une page de l'app (`tauri.localhost`, `tauri://localhost`, `localhost`) | fenêtre intégrée |
| `http(s)://` vers tout autre site | **navigateur du système**, aucune fenêtre créée |
| tout le reste (`file:`, `javascript:`, `data:`, `blob:`, autres schémas) | refusé (message sur la sortie d'erreur) |

Pourquoi `about:blank` reste intégré : les réglages Last.fm et Libre.fm font `window.open('')` puis `authWindow.location.href = <page de connexion>`. Seule une fenêtre que la page contrôle permet ça.
Pourquoi les pages de l'app restent intégrées : « Open in new tab » du menu contextuel ouvre `window.location.origin + /album/...`, que le navigateur du système ne pourrait pas servir.

Les fenêtres intégrées n'ont **aucune permission Tauri** : la capacité `default` ne vise que la fenêtre `main` (`src-tauri/capabilities/default.json`), et les scripts des ponts (`desktop/*-bridge.js`) ne leur sont pas injectés.

Les tests de la règle sont dans `popups.rs` ; le workflow Check les lance (`cargo test`, sur Linux).

## 2. CSP

Ce que la politique **fait** :

- les scripts ne peuvent venir que de l'app, de `blob:` (ffmpeg) et de 4 sites précis (`plausible.canine.tools`, `challenges.cloudflare.com`, `cdn.jsdelivr.net`, `tenor.com`) ; un `<script src="https://autre-site">` injecté dans la page ne s'exécute pas ;
- les `<script>` inline de la page sont refusés, sauf celui de `index.html` (Tauri l'autorise par empreinte au moment du build) ;
- pas d'`<object>`/`<embed>` (`object-src 'none'`), pas de `<base>` détourné (`base-uri 'self'`) ;
- les cadres (`<iframe>`) sont limités à YouTube, Cloudflare Turnstile et Tenor.

Ce que la politique **ne fait pas**, et pourquoi (choix délibérés, tous liés au code de l'app) :

| Directive large | Raison |
|---|---|
| `connect-src https: http: wss: ws:` | l'utilisateur saisit des adresses libres : instances d'API personnalisées, serveur ListenBrainz et Maloja, salon d'écoute. Une liste fermée casserait ces fonctions. Conséquence : la CSP **n'empêche pas** l'envoi de données vers un site quelconque |
| `script-src-attr 'unsafe-inline'` | 26 attributs `onclick=` etc. sont générés dans `index.html`, `ui.js`, `profile.js`… Les interdire casserait des boutons |
| `style-src 'unsafe-inline' https:` | le thème personnalisé crée un `<style>` à l'exécution (voir le script en tête de `index.html`) ; les polices par URL chargent une feuille de style externe |
| `dangerousDisableAssetCspModification: ["style-src"]` | sans cela, Tauri ajoute un jeton (nonce) à `style-src`, ce qui **désactive** `'unsafe-inline'` et casserait les styles inline et le thème personnalisé |
| `img-src`, `media-src` avec `https: http:` | pochettes (TIDAL, wsrv.nl, DiceBear…), flux audio, images collées dans le chat, serveurs locaux |
| pas de `'unsafe-eval'` | un seul `new Function` existe (`js/accounts/pocketbase.js`), dans un `try/catch` qui retourne la valeur de repli : au pire la reprise d'un vieux format de donnée est ignorée |
| `'wasm-unsafe-eval'` | ffmpeg (conversion audio) est du WebAssembly |

Donc : cette CSP **réduit** ce qu'une faille d'injection HTML pourrait faire (pas de script distant, pas de plugin), elle ne la rend pas inoffensive.

`devCsp` est à `null` : `bun run tauri dev` n'est pas bridé (le serveur de développement a besoin de scripts inline et de WebSocket).

### Si une nouvelle version de Monochrome utilise un nouveau site

Le symptôme est une fonction qui ne charge plus, et un message `Refused to load ... because it violates the following Content Security Policy directive` dans la console. Ajouter le site à la directive concernée dans `tauri.conf.json` :

| Message | Directive |
|---|---|
| `Refused to load the script` | `script-src` |
| `Refused to frame` | `frame-src` |
| `Refused to connect` | `connect-src` (déjà ouverte à `https:`, `http:`, `wss:` et `ws:` : seul un autre schéma poserait problème) |

### Voir les violations dans l'app de test

Lancer l'exe avec le débogage à distance, puis ouvrir `http://localhost:9222/json` dans un navigateur pour trouver la page, ou brancher les outils de développement de Chrome :

```powershell
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-port=9222'
& '.\Monochrome Desktop Test.exe'
```

(La variable ne vaut que pour cette fenêtre PowerShell. L'ouvrir seulement sur la machine de test : le port donne le contrôle de la page à tout programme local.)
