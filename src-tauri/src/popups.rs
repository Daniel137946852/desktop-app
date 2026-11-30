//! Politique des fenêtres que la page demande d'ouvrir (`window.open`,
//! liens `target="_blank"`).
//!
//! Avant, toute demande créait une fenêtre intégrée : un lien vers GitHub ou
//! Ko-fi s'ouvrait dans une fenêtre sans barre d'adresse, et rien n'empêchait
//! une page d'ouvrir une adresse `file://`. Maintenant :
//!
//! | Adresse demandée                              | Résultat                       |
//! |-----------------------------------------------|--------------------------------|
//! | `about:blank`                                 | fenêtre intégrée               |
//! | une page de l'app (`tauri.localhost`, ...)    | fenêtre intégrée               |
//! | `http(s)` vers n'importe quel autre site      | navigateur du système          |
//! | tout le reste (`file:`, `javascript:`, ...)   | refusé                         |
//!
//! `about:blank` doit rester intégré : les réglages Last.fm et Libre.fm
//! ouvrent `window.open('')` puis envoient la fenêtre vers la page de
//! connexion (`authWindow.location.href = ...`), ce qu'un navigateur externe
//! ne permettrait pas. Les fenêtres intégrées n'ont aucune permission Tauri
//! (la capacité `default` ne vise que la fenêtre `main`).

use tauri::Url;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Popup {
    /// Créer une fenêtre dans l'app.
    InApp,
    /// Ouvrir l'adresse dans le navigateur du système, pas de fenêtre.
    System,
    /// Ne rien ouvrir.
    Deny,
}

/// Décide ce qu'on fait d'une demande d'ouverture de fenêtre.
pub(crate) fn classify(url: &Url) -> Popup {
    match url.scheme() {
        "about" => {
            if url.as_str() == "about:blank" {
                Popup::InApp
            } else {
                Popup::Deny
            }
        }
        // Windows et Android servent l'app sur http://tauri.localhost ;
        // macOS et Linux sur tauri://localhost.
        "tauri" => {
            if url.host_str() == Some("localhost") {
                Popup::InApp
            } else {
                Popup::Deny
            }
        }
        "http" | "https" => {
            if is_app_host(url.host_str()) {
                Popup::InApp
            } else {
                Popup::System
            }
        }
        _ => Popup::Deny,
    }
}

/// Vrai pour les pages servies par l'app elle-même (le menu « Open in new
/// tab » ouvre une adresse de l'app) et par le serveur de développement.
fn is_app_host(host: Option<&str>) -> bool {
    matches!(host, Some("tauri.localhost") | Some("localhost"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(url: &str) -> Popup {
        classify(&Url::parse(url).expect("adresse de test valide"))
    }

    #[test]
    fn blank_popup_stays_in_app() {
        assert_eq!(kind("about:blank"), Popup::InApp);
    }

    #[test]
    fn other_about_pages_are_denied() {
        assert_eq!(kind("about:config"), Popup::Deny);
        assert_eq!(kind("about:blank#x"), Popup::Deny);
    }

    #[test]
    fn app_pages_stay_in_app() {
        assert_eq!(kind("http://tauri.localhost/album/1"), Popup::InApp);
        assert_eq!(kind("tauri://localhost/album/1"), Popup::InApp);
        assert_eq!(kind("http://localhost:1420/"), Popup::InApp);
    }

    #[test]
    fn external_sites_go_to_the_system_browser() {
        assert_eq!(kind("https://github.com/monochrome-music"), Popup::System);
        assert_eq!(kind("https://www.last.fm/api/auth/?api_key=x"), Popup::System);
        assert_eq!(kind("http://example.com/a?b=c"), Popup::System);
    }

    #[test]
    fn lookalike_hosts_are_not_the_app() {
        assert_eq!(kind("https://tauri.localhost.evil.com/"), Popup::System);
        assert_eq!(kind("https://evil.com/tauri.localhost"), Popup::System);
        assert_eq!(kind("https://localhost.evil.com/"), Popup::System);
        assert_eq!(kind("tauri://evil.com/"), Popup::Deny);
    }

    #[test]
    fn dangerous_schemes_are_denied() {
        assert_eq!(kind("file:///C:/Windows/win.ini"), Popup::Deny);
        assert_eq!(kind("javascript:alert(1)"), Popup::Deny);
        assert_eq!(kind("data:text/html,<script>1</script>"), Popup::Deny);
        assert_eq!(kind("blob:http://tauri.localhost/1234"), Popup::Deny);
        assert_eq!(kind("ms-settings:privacy"), Popup::Deny);
        assert_eq!(kind("monochrome://auth-callback?secret=x"), Popup::Deny);
    }
}
