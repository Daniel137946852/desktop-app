use std::{
    sync::{Mutex, MutexGuard},
    time::Duration,
};
use tauri::{
    webview::PageLoadEvent, window::Color, Manager, WebviewUrl,
    WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_opener::OpenerExt;
use tauri_plugin_window_state::StateFlags;

mod auth;
mod discord;
mod media;
mod popups;
mod settings;
mod tray;
mod updater;

/// Scripts injectés dans la fenêtre principale à chaque chargement de page.
/// Ils vivent dans `desktop/` : la CI ne les écrase pas (voir desktop/README.md).
const DISCORD_BRIDGE: &str = include_str!("../../desktop/discord-bridge.js");
const MEDIA_BRIDGE: &str = include_str!("../../desktop/media-bridge.js");
const AUTH_BRIDGE: &str = include_str!("../../desktop/auth-bridge.js");

/// Verrouille un `Mutex` même s'il a été empoisonné par un panic ailleurs.
/// Un état un peu périmé vaut mieux qu'un crash en cascade de l'app.
pub(crate) fn lock_or_recover<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Doit rester le premier plugin : une 2e instance ne doit rien lancer,
        // seulement ramener la fenêtre existante au premier plan.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tray::show_main(app);
        }))
        // Liens monochrome://... (retour de la connexion par le navigateur,
        // voir auth.rs). Après single-instance : une 2e instance lancée par
        // un lien lui transmet l'adresse (fonction « deep-link » du plugin).
        .plugin(tauri_plugin_deep_link::init())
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
        // Touches multimédia du clavier. Aucune touche n'est prise au système
        // ici : media::sync_keys le fait quand un morceau est chargé.
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(media::on_shortcut)
                .build(),
        )
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .manage(updater::PendingUpdate::default())
        .manage(media::Keys::default())
        .manage(auth::Auth::default())
        .invoke_handler(tauri::generate_handler![
            discord::discord_update_song,
            discord::discord_clear_activity,
            tray::desktop_now_playing,
            auth::desktop_begin_login,
            auth::desktop_login_via_browser
        ])
        .setup(|app| {
            // Les états doivent exister avant la fenêtre : la page peut
            // appeler les commandes dès son chargement.
            let config_dir = app.path().app_config_dir().ok();

            app.manage(settings::Settings::load(
                config_dir
                    .as_ref()
                    .map(|dir| dir.join("desktop-settings.json")),
            ));

            app.manage(discord::Discord::start(
                config_dir.map(|dir| dir.join("discord-rpc-disabled")),
            ));

            auth::setup(app);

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

            let window = WebviewWindowBuilder::new(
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
            .initialization_script(MEDIA_BRIDGE)
            .initialization_script(AUTH_BRIDGE)
            .on_new_window(move |url, features| {
                // Qui a le droit à une fenêtre intégrée : voir popups.rs.
                // Les sites externes vont dans le navigateur du système, le
                // reste (file:, javascript:, ...) est refusé.
                match popups::classify(&url) {
                    popups::Popup::InApp => {}
                    popups::Popup::System => {
                        if let Err(e) = window_handle
                            .opener()
                            .open_url(url.as_str(), None::<&str>)
                        {
                            eprintln!("could not open {}: {}", url, e);
                        }

                        return tauri::webview::NewWindowResponse::Deny;
                    }
                    popups::Popup::Deny => {
                        eprintln!("popup refused: {}", url);

                        return tauri::webview::NewWindowResponse::Deny;
                    }
                }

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

            // La croix de la fenêtre : cacher (la musique continue, l'icône du
            // tray reste) ou quitter, selon le réglage « Close to tray ».
            // On quitte toujours par tray::quit, qui laisse la page écrire la
            // file d'attente avant la fermeture.
            let close_handle = app.handle().clone();
            window.on_window_event(move |event| {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();

                    let close_to_tray = close_handle
                        .state::<settings::Settings>()
                        .get()
                        .close_to_tray;

                    if close_to_tray {
                        if let Some(main) =
                            close_handle.get_webview_window("main")
                        {
                            let _ = main.hide();
                        }
                    } else {
                        tray::quit(&close_handle);
                    }
                }
            });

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

            tray::build(app)?;

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
