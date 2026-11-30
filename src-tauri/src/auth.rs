//! Connexion par le navigateur du système.
//!
//! Google refuse la connexion dans une fenêtre intégrée à une application.
//! On reprend donc le mécanisme déjà utilisé par l'app mobile de Monochrome :
//!
//! 1. l'utilisateur clique sur « Connect with Google » (ou GitHub, Discord) ;
//!    `desktop/auth-bridge.js` transforme la requête de connexion en
//!    connexion « native » et appelle `desktop_begin_login` ;
//! 2. `desktop_begin_login` ouvre l'adresse du fournisseur dans le navigateur
//!    du système et note qu'une connexion est en cours ;
//! 3. à la fin, le serveur d'authentification redirige vers
//!    `monochrome://auth-callback?...` : le système relance l'app (ou prévient
//!    l'instance déjà ouverte), qui transmet l'adresse à la page
//!    (`window.__monochromeDesktop.authCallback`). La page enregistre le jeton
//!    et se recharge, exactement comme le fait l'app mobile.
//!
//! Protection : un lien `monochrome://auth-callback?...` n'est accepté que
//! si une connexion a été lancée depuis l'app il y a moins de 10 minutes, et
//! une seule fois. Sans cela, une page web pourrait connecter l'app à un
//! compte choisi par un tiers.

use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

use tauri::{AppHandle, Manager, Url};
use tauri_plugin_deep_link::DeepLinkExt;
use tauri_plugin_opener::OpenerExt;

use crate::{lock_or_recover, settings::Settings, tray};

const SCHEME: &str = "monochrome";
const HOST: &str = "auth-callback";
const LOGIN_TIMEOUT: Duration = Duration::from_secs(10 * 60);

/// État partagé (`.manage(...)` dans `lib.rs`).
#[derive(Default)]
pub struct Auth {
    pending_since: Mutex<Option<Instant>>,
}

impl Auth {
    fn begin(&self) {
        *lock_or_recover(&self.pending_since) = Some(Instant::now());
    }

    /// Vrai une seule fois par connexion lancée, et seulement si elle date
    /// de moins de 10 minutes.
    fn take_pending(&self) -> bool {
        let started = lock_or_recover(&self.pending_since).take();
        started.is_some_and(|at| at.elapsed() <= LOGIN_TIMEOUT)
    }
}

/// Le réglage « Sign in via system browser » du menu du tray est-il coché ?
#[tauri::command]
pub fn desktop_login_via_browser(app: AppHandle) -> bool {
    app.state::<Settings>().get().system_browser_login
}

/// Ouvre l'adresse de connexion du fournisseur dans le navigateur du système.
#[tauri::command]
pub async fn desktop_begin_login(
    url: String,
    app: AppHandle,
) -> Result<(), String> {
    let parsed =
        Url::parse(&url).map_err(|e| format!("invalid login URL: {e}"))?;

    if parsed.scheme() != "https" || parsed.host_str().is_none() {
        return Err("the login URL must be https".to_string());
    }

    app.opener()
        .open_url(parsed.as_str(), None::<&str>)
        .map_err(|e| format!("cannot open the system browser: {e}"))?;

    app.state::<Auth>().begin();

    Ok(())
}

/// Branche la réception des liens `monochrome://...`.
pub fn setup(app: &mut tauri::App) {
    let handle = app.handle().clone();

    app.deep_link().on_open_url(move |event| {
        let urls: Vec<String> =
            event.urls().iter().map(|url| url.to_string()).collect();

        handle_urls(&handle, &urls);
    });

    // App lancée par le lien lui-même (fermée pendant la connexion) : il n'y a
    // alors aucune connexion en cours, le lien sera ignoré.
    if let Ok(Some(urls)) = app.deep_link().get_current() {
        let urls: Vec<String> = urls.iter().map(|url| url.to_string()).collect();

        handle_urls(app.handle(), &urls);
    }

    // Le programme d'installation enregistre déjà le protocole. Une version
    // « portable » (un .exe lancé sans installation) ou lancée depuis les
    // sources n'a pas cette étape : on l'enregistre donc à chaque démarrage,
    // pour l'utilisateur courant seulement (sans droits administrateur). Il
    // pointe ainsi toujours vers l'exécutable en cours, même déplacé.
    // Impossible sous macOS : le protocole y est fixé par l'application.
    #[cfg(any(windows, target_os = "linux"))]
    {
        if let Err(e) = app.deep_link().register(SCHEME) {
            eprintln!("auth: protocole {SCHEME}:// non enregistré: {e}");
        }
    }
}

fn handle_urls(app: &AppHandle, urls: &[String]) {
    for raw in urls {
        let Ok(url) = Url::parse(raw) else {
            continue;
        };

        if url.scheme() != SCHEME || url.host_str() != Some(HOST) {
            continue;
        }

        if !app.state::<Auth>().take_pending() {
            eprintln!("auth: lien ignoré, aucune connexion en cours");
            continue;
        }

        deliver(app, &url);
        return;
    }
}

/// Transmet le lien à la page, et ramène la fenêtre au premier plan.
fn deliver(app: &AppHandle, url: &Url) {
    tray::show_main(app);

    // Ne jamais journaliser ce lien : il contient le jeton de connexion.
    let Ok(literal) = serde_json::to_string(url.as_str()) else {
        return;
    };

    let Some(window) = app.get_webview_window("main") else {
        return;
    };

    let js = format!(
        "window.__monochromeDesktop && window.__monochromeDesktop.authCallback({literal});"
    );

    if let Err(e) = window.eval(js) {
        eprintln!("auth: lien non transmis à la page: {e}");
    }
}
