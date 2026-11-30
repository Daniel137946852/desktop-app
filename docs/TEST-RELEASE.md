# Release de test

Un installeur Windows construit par GitHub à partir de la branche `release-test`
(workflow `.github/workflows/release-test.yml`). Rien n'est publié : tu le
télécharges, tu l'essaies, tu le désinstalles.

## Obtenir l'installeur

1. Sur GitHub, dans ton fork : **Actions** → **Release test** → la dernière exécution.
2. En bas de la page, section **Artifacts** : télécharger `monochrome-desktop-test-windows` (un .zip, conservé 14 jours).
3. Décompresser, puis lancer le fichier `…-setup.exe`.
4. Windows affiche « Windows a protégé votre ordinateur » (SmartScreen), car l'installeur n'est pas signé : **Informations complémentaires** → **Exécuter quand même**.

Le résumé de l'exécution donne la taille et l'empreinte SHA-256 du fichier, pour vérifier qu'il n'a pas été altéré.

## Ce qui est volontairement différent d'une vraie release

- **Nom et identifiant « Monochrome Desktop Test ».** Il s'installe à côté d'une éventuelle version officielle sans la remplacer, et ses données (connexion, réglages) restent séparées.
- **Aucune mise à jour automatique.** Les clés et l'adresse de mise à jour du projet appartiennent à l'auteur d'origine : une version de test ne doit jamais proposer de s'y remplacer. L'entrée « No update ready » du tray reste donc grisée.
- **Non signé** (pas de clé de signature), d'où l'avertissement SmartScreen.

Pour désinstaller : **Paramètres Windows** → **Applications** → **Monochrome Desktop Test**.

## Test en 15 minutes, dans cet ordre

1. **Lancement :** la fenêtre s'ouvre en plein écran, sans flash blanc, texte en Inter.
2. **Hors réseau :** couper le Wi-Fi, relancer : l'app s'ouvre et le texte est toujours en Inter. Rallumer ensuite.
3. **Lecture :** lancer un morceau. Clic droit sur l'icône du tray : le morceau en cours s'affiche, Play/Pause, Previous et Next agissent.
4. **Fermeture vers le tray :** la croix cache la fenêtre, la musique continue. Un clic gauche sur l'icône la ramène.
5. **Touches multimédia** (clavier) : lecture/pause, suivant, précédent, fenêtre cachée comprise. **Une seule action par appui.** Si ça se déclenche deux fois, décocher « Media keys » dans le tray et me le dire.
6. **Une seule instance :** relancer l'app depuis le menu Démarrer : aucune 2ᵉ fenêtre, la première revient au premier plan.
7. **Mémorisation :** redimensionner et déplacer la fenêtre, quitter par « Quit » du tray, relancer : même taille et même place.
8. **Discord** (si Discord est ouvert) : « Écoute » avec titre, artiste, pochette et barre de progression.
9. **Connexion :** « Connect with Google » ouvre le navigateur du système ; après connexion, l'app revient et affiche « Signed in as … ». Si « Login failed » apparaît, décocher « Sign in via system browser » dans le tray et me le dire.
10. **Désinstaller** proprement.

Les listes complètes, étape par étape, sont dans [BASELINE.md](BASELINE.md).

## Si quelque chose ne va pas

Noter ce qui a été fait, ce qui s'est passé (une capture d'écran aide), et quelle case du tray était cochée. L'app n'écrit pas de journal dans la version installée : c'est la description qui permet de retrouver la cause.
