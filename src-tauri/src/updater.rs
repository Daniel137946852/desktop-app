//! Mises à jour en arrière-plan, sans jamais interrompre la musique.
//!
//! Avant : au lancement, l'app téléchargeait la mise à jour puis redémarrait
//! toute seule, y compris en plein morceau.
//!
//! Maintenant :
//! 1. un thread dédié cherche une mise à jour au lancement puis toutes les 6 h ;
//! 2. si elle existe, elle est téléchargée et vérifiée (signature) en
//!    arrière-plan, **sans rien installer** ;
//! 3. l'entrée « Install update … and restart » du menu de la zone de
//!    notification (tray) s'active ; l'installation n'a lieu qu'au clic.

// En build debug la recherche de mise à jour est désactivée (voir lib.rs).
#![cfg_attr(debug_assertions, allow(dead_code))]

use std::{sync::Mutex, time::Duration};

use tauri::{menu::MenuItem, AppHandle, Manager, Wry};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::lock_or_recover;

/// Identifiant de l'entrée de menu du tray.
pub const MENU_ID: &str = "install_update";

const CHECK_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);

/// Mise à jour déjà téléchargée et vérifiée, en attente d'installation.
struct Ready {
    update: Update,
    bytes: Vec<u8>,
}

/// État partagé (`.manage(...)` dans `lib.rs`).
#[derive(Default)]
pub struct PendingUpdate(Mutex<Option<Ready>>);

fn install_label(version: &str) -> String {
    format!("Install update v{version} and restart")
}

/// Lance le thread qui cherche et télécharge les mises à jour.
pub fn spawn_background_checks(app: AppHandle<Wry>, item: MenuItem<Wry>) {
    let spawned = std::thread::Builder::new()
        .name("updater".into())
        .spawn(move || loop {
            tauri::async_runtime::block_on(check_and_download(&app, &item));
            std::thread::sleep(CHECK_INTERVAL);
        });

    if let Err(e) = spawned {
        eprintln!("updater: impossible de démarrer le thread: {e}");
    }
}

async fn check_and_download(app: &AppHandle<Wry>, item: &MenuItem<Wry>) {
    // Une mise à jour attend déjà d'être installée : inutile de recommencer.
    if lock_or_recover(&app.state::<PendingUpdate>().0).is_some() {
        return;
    }

    let updater = match app.updater() {
        Ok(updater) => updater,
        Err(e) => {
            eprintln!("updater: initialisation impossible: {e}");
            return;
        }
    };

    let update = match updater.check().await {
        Ok(Some(update)) => update,
        Ok(None) => return,
        Err(e) => {
            eprintln!("updater: vérification impossible: {e}");
            return;
        }
    };

    let version = update.version.clone();

    // `download` vérifie la signature avant de rendre les octets.
    let bytes = match update.download(|_, _| {}, || {}).await {
        Ok(bytes) => bytes,
        Err(e) => {
            eprintln!("updater: téléchargement de v{version} impossible: {e}");
            return;
        }
    };

    *lock_or_recover(&app.state::<PendingUpdate>().0) = Some(Ready { update, bytes });

    if let Err(e) = item.set_text(install_label(&version)) {
        eprintln!("updater: menu non mis à jour: {e}");
    }
    let _ = item.set_enabled(true);
}

/// Installe la mise à jour téléchargée puis relance l'app.
/// Appelée uniquement sur clic de l'utilisateur dans le menu du tray.
pub fn install_now(app: &AppHandle<Wry>, item: &MenuItem<Wry>) {
    let ready = lock_or_recover(&app.state::<PendingUpdate>().0).take();
    let Some(Ready { update, bytes }) = ready else {
        return;
    };

    let version = update.version.clone();
    let _ = item.set_text("Installing update…");
    let _ = item.set_enabled(false);

    let app = app.clone();
    let item = item.clone();

    // Hors du thread des événements de menu : l'installation peut durer.
    std::thread::spawn(move || {
        let result = update.install(&bytes);
        match result {
            // Sous Windows l'installeur quitte l'app lui-même avant d'arriver ici.
            Ok(()) => app.restart(),
            Err(e) => {
                eprintln!("updater: installation de v{version} impossible: {e}");
                // On remet la mise à jour en attente pour pouvoir réessayer.
                *lock_or_recover(&app.state::<PendingUpdate>().0) = Some(Ready { update, bytes });
                let _ = item.set_text(install_label(&version));
                let _ = item.set_enabled(true);
            }
        }
    });
}
