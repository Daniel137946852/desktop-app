use std::sync::{Mutex, MutexGuard};
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    Manager, WebviewUrl, WebviewWindowBuilder,
};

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

            WebviewWindowBuilder::new(
                app,
                "main",
                WebviewUrl::App("index.html".into()),
            )
            .title("Monochrome Desktop")
            .resizable(true)
            .maximized(true)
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
