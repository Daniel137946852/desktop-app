# Release de test

Une version Windows construite par GitHub à partir de la branche `release-test`
(workflow `.github/workflows/release-test.yml`), sous deux formes. Rien n'est
publié : tu télécharges, tu essaies, tu supprimes.

| Forme | Artifact | À utiliser si |
|---|---|---|
| **`.exe` portable** | `monochrome-desktop-test-portable` | tu veux juste double-cliquer, sans rien installer (recommandé) |
| Installeur | `monochrome-desktop-test-windows` | tu veux tester l'installation, l'entrée du menu Démarrer et la désinstallation |

## Obtenir le `.exe` portable

1. Sur GitHub, dans ton fork : **Actions** → **Release test** → la dernière exécution.
2. En bas de la page, section **Artifacts** : télécharger `monochrome-desktop-test-portable` (un .zip, conservé 14 jours).
3. Décompresser, puis double-cliquer sur `Monochrome Desktop Test.exe`.
4. Windows affiche « Windows a protégé votre ordinateur » (SmartScreen), car le fichier n'est pas signé : **Informations complémentaires** → **Exécuter quand même**.

Il lui faut seulement **WebView2**, déjà présent sur Windows 11. Le fichier est autonome : l'interface est dedans, tu peux le ranger où tu veux.

Le résumé de l'exécution donne la taille et l'empreinte SHA-256 de chaque fichier, pour vérifier qu'il n'a pas été altéré.

### Particularités du `.exe` portable

- **Il n'est pas installé :** aucune entrée dans le menu Démarrer ni dans « Applications ». Pour le relancer, double-cliquer à nouveau (ou le retrouver dans la zone de notification s'il tourne déjà).
- **Le protocole `monochrome://`** (retour de la connexion par le navigateur) est enregistré par l'app elle-même à chaque lancement, pour ton compte Windows seulement. Il pointe vers l'emplacement actuel du fichier : si tu le déplaces, relance-le une fois.
- **Ses données** (connexion, réglages, file d'attente) sont dans deux dossiers, à supprimer pour repartir de zéro : `%APPDATA%\com.monochrome-music.monochrome.test` et `%LOCALAPPDATA%\com.monochrome-music.monochrome.test`.

## Obtenir l'installeur

Même chemin, artifact `monochrome-desktop-test-windows`, puis lancer le fichier `…-setup.exe` (même avertissement SmartScreen). Désinstallation : **Paramètres Windows** → **Applications** → **Monochrome Desktop Test**.

## Ce qui est volontairement différent d'une vraie release

- **Nom et identifiant « Monochrome Desktop Test ».** Il tourne à côté d'une éventuelle version officielle sans la remplacer, et ses données restent séparées.
- **Aucune mise à jour automatique.** Les clés et l'adresse de mise à jour du projet appartiennent à l'auteur d'origine : une version de test ne doit jamais proposer de s'y remplacer. L'entrée « No update ready » du tray reste donc grisée.
- **Non signé** (pas de clé de signature), d'où l'avertissement SmartScreen.

## Test en 15 minutes, dans cet ordre

1. **Lancement :** la fenêtre s'ouvre en plein écran, sans flash blanc, texte en Inter.
2. **Hors réseau :** couper le Wi-Fi, relancer : l'app s'ouvre et le texte est toujours en Inter. Rallumer ensuite.
3. **Lecture :** lancer un morceau. Clic droit sur l'icône du tray : le morceau en cours s'affiche, Play/Pause, Previous et Next agissent.
4. **Fermeture vers le tray :** la croix cache la fenêtre, la musique continue. Un clic gauche sur l'icône la ramène.
5. **Touches multimédia** (clavier) : lecture/pause, suivant, précédent, fenêtre cachée comprise. **Une seule action par appui.** Si ça se déclenche deux fois, décocher « Media keys » dans le tray et me le dire.
6. **Une seule instance :** relancer le `.exe` : aucune 2ᵉ fenêtre, la première revient au premier plan.
7. **Mémorisation :** redimensionner et déplacer la fenêtre, quitter par « Quit » du tray, relancer : même taille et même place.
8. **Discord** (si Discord est ouvert) : « Écoute » avec titre, artiste, pochette et barre de progression.
9. **Connexion :** « Connect with Google » ouvre le navigateur du système ; après connexion, l'app revient et affiche « Signed in as … ». Si « Login failed » apparaît, décocher « Sign in via system browser » dans le tray et me le dire.

Les listes complètes, étape par étape, sont dans [BASELINE.md](BASELINE.md).

## Si quelque chose ne va pas

Noter ce qui a été fait, ce qui s'est passé (une capture d'écran aide), et quelle case du tray était cochée. L'app n'écrit pas de journal dans la version installée ou portable : c'est la description qui permet de retrouver la cause.
