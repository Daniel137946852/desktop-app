use std::{
    sync::{Mutex, MutexGuard},
    time::Duration,
};
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    webview::PageLoadEvent,
    window::Color,
    Manager, WebviewUrl, WebviewWindowBuilder,
};
use tauri_plugin_window_state::StateFlags;

mod discord;
mod updater;

/// Pont Discord injecté dans la fenêtre principale à chaque chargement de page.
/// Le fichier vit dans `desktop/` : la CI ne l'écrase pas (voir desktop/README.md).
const DISCORD_BRIDGE: &str = include_str!("../../desktop/discord-bridge.js");

/// Verrouille un `Mutex` même s'il a été empoisonné par un panic ailleurs.
/// Un état un peu périmé vaut mieux qu'un crash en cascade de l'app.
pub(crate) fn lock_or_recover<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn rpc_label(enabled: bool) -> &'static str {
    if enabled {
        "Disable Discord RPC"
    } else {
        "Enable Discord RPC"
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Doit rester le premier plugin : une 2e instance ne doit rien lancer,
        // seulement ramener la fenêtre existante au premier plan.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        // Mémorise taille, position et état agrandi de la fenêtre principale.
        // Pas la visibilité (gérée plus bas) ni les popups de connexion.
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(
                    StateFlags::SIZE
                        | StateFlags::POSITION
                        | StateFlags::MAXIMIZED,
                )
                .with_filter(|label| label == "main")
                .build(),
        )
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .manage(updater::PendingUpdate::default())
        .invoke_handler(tauri::generate_handler![
            discord::discord_update_song,
            discord::discord_clear_activity
        ])
        .setup(|app| {
            // L'état Discord doit exister avant la fenêtre : la page peut
            // appeler les commandes dès son chargement.
            let discord_flag = app
                .path()
                .app_config_dir()
                .ok()
                .map(|dir| dir.join("discord-rpc-disabled"));

            app.manage(discord::Discord::start(discord_flag));

            let discord_enabled =
                app.state::<discord::Discord>().is_enabled();

            let window_handle = app.handle().clone();

            // Premier lancement (aucune taille mémorisée) : plein écran,
            // comme avant. Ensuite le plugin restaure la fenêtre à l'identique.
            let first_launch = app
                .path()
                .app_config_dir()
                .map(|dir| {
                    !dir.join(tauri_plugin_window_state::DEFAULT_FILENAME)
                        .exists()
                })
                .unwrap_or(true);

            WebviewWindowBuilder::new(
                app,
                "main",
                WebviewUrl::App("index.html".into()),
            )
            .title("Monochrome Desktop")
            .resizable(true)
            .min_inner_size(400.0, 500.0)
            .maximized(first_launch)
            // Cachée et noire jusqu'à la fin du chargement : plus de flash blanc.
            .visible(false)
            .background_color(Color(0, 0, 0, 255))
            .on_page_load(|window, payload| {
                if payload.event() == PageLoadEvent::Finished {
                    let _ = window.show();
                }
            })
            .initialization_script(DISCORD_BRIDGE)
            .on_new_window(move |url, features| {
                // Même nanoseconde = même label = erreur de création : on
                // refuse alors la popup au lieu de faire planter l'app.
                let nanos = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or_default();

                let label = format!("popup-{}", nanos);

                let popup = WebviewWindowBuilder::new(
                    &window_handle,
                    label,
                    WebviewUrl::External(url),
                )
                .title("Monochrome Account Linker")
                .window_features(features)
                .build();

                match popup {
                    Ok(window) => {
                        tauri::webview::NewWindowResponse::Create {
                            window,
                        }
                    }
                    Err(e) => {
                        eprintln!(
                            "popup window creation failed: {}",
                            e
                        );

                        tauri::webview::NewWindowResponse::Deny
                    }
                }
            })
            .build()?;

            // Filet de sécurité : si la page ne finit jamais de charger
            // (réseau, erreur), la fenêtre ne doit pas rester invisible.
            let fallback_handle = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(8));

                if let Some(window) =
                    fallback_handle.get_webview_window("main")
                {
                    if !window.is_visible().unwrap_or(true) {
                        let _ = window.show();
                    }
                }
            });

            let toggle_rpc = MenuItem::with_id(
                app,
                "toggle_rpc",
                rpc_label(discord_enabled),
                true,
                None::<&str>,
            )?;

            // Désactivée tant qu'aucune mise à jour n'est prête (voir updater.rs).
            let install_update = MenuItem::with_id(
                app,
                updater::MENU_ID,
                "No update ready",
                false,
                None::<&str>,
            )?;

            let quit = MenuItem::with_id(
                app,
                "quit",
                "Quit",
                true,
                None::<&str>,
            )?;

            let menu = Menu::with_items(
                app,
                &[
                    &toggle_rpc,
                    &install_update,
                    &quit,
                ],
            )?;

            // La recherche de mise à jour ne tourne qu'en build release.
            #[cfg(not(debug_assertions))]
            updater::spawn_background_checks(
                app.handle().clone(),
                install_update.clone(),
            );

            let toggle_rpc_clone = toggle_rpc.clone();
            let install_update_clone = install_update.clone();

            let mut tray = TrayIconBuilder::new()
                .menu(&menu)
                .on_menu_event(move |app, event| {
                    match event.id().as_ref() {
                        "toggle_rpc" => {
                            let enabled = app
                                .state::<discord::Discord>()
                                .toggle();

                            let _ = toggle_rpc_clone
                                .set_text(rpc_label(enabled));
                        }

                        updater::MENU_ID => {
                            updater::install_now(
                                app,
                                &install_update_clone,
                            );
                        }

                        "quit" => {
                            app.exit(0);
                        }

                        _ => {}
                    }
                });

            // Sans icône par défaut on garde quand même le tray (icône vide)
            // plutôt que de planter au lancement.
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }

            tray.build(app)?;

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
