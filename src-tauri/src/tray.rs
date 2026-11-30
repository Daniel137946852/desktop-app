//! Icône et menu de la zone de notification (tray).
//!
//! Clic gauche : ramène la fenêtre. Clic droit : menu avec le morceau en
//! cours, les commandes de lecture, et les réglages de l'app desktop.

use std::time::Duration;

use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager,
};

use crate::{
    discord::Discord,
    media::{self, Action},
    settings::Settings,
    updater,
};

const TRAY_ID: &str = "main";
const NOTHING_PLAYING: &str = "Nothing playing";
const MAX_LABEL: usize = 60;
const MAX_TOOLTIP: usize = 100;

/// Entrées du menu que la lecture met à jour (`app.manage(...)` plus bas).
pub struct TrayState {
    now_playing: MenuItem<tauri::Wry>,
    play_pause: MenuItem<tauri::Wry>,
}

/// Ramène la fenêtre principale au premier plan.
pub fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn toggle_main(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };

    let visible = window.is_visible().unwrap_or(false)
        && !window.is_minimized().unwrap_or(false);

    if visible {
        let _ = window.hide();
    } else {
        show_main(app);
    }
}

/// Quitte l'application proprement.
///
/// La page est d'abord prévenue comme si on la fermait : l'app y écrit alors
/// la file d'attente et vide l'historique d'écoute. L'arrêt est différé de
/// quelques instants pour lui laisser le temps de le faire.
pub fn quit(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.eval("window.dispatchEvent(new Event('beforeunload'));");
    }

    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(400));
        app.exit(0);
    });
}

fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }

    let cut: String = text.chars().take(max.saturating_sub(1)).collect();
    format!("{cut}…")
}

/// Appelée par `desktop/media-bridge.js` quand le morceau ou l'état change.
/// Un titre vide signifie « rien n'est chargé ».
#[tauri::command]
pub async fn desktop_now_playing(
    title: String,
    artist: String,
    playing: bool,
    app: AppHandle,
) {
    let Some(tray) = app.try_state::<TrayState>() else {
        return;
    };

    let title = title.trim();
    let artist = artist.trim();
    let loaded = !title.is_empty();

    let text = if !loaded {
        NOTHING_PLAYING.to_string()
    } else if artist.is_empty() {
        title.to_string()
    } else {
        format!("{title} — {artist}")
    };

    let _ = tray.now_playing.set_text(clip(&text, MAX_LABEL));

    let play_pause = match (loaded, playing) {
        (false, _) => "Play / Pause",
        (true, true) => "Pause",
        (true, false) => "Play",
    };
    let _ = tray.play_pause.set_text(play_pause);

    if let Some(icon) = app.tray_by_id(TRAY_ID) {
        let tooltip = if loaded {
            clip(&text, MAX_TOOLTIP)
        } else {
            "Monochrome".to_string()
        };
        let _ = icon.set_tooltip(Some(tooltip));
    }

    media::set_track_loaded(&app, loaded);
}

pub fn build(app: &mut tauri::App) -> tauri::Result<()> {
    let now_playing = MenuItem::with_id(
        app,
        "now_playing",
        NOTHING_PLAYING,
        false,
        None::<&str>,
    )?;
    let play_pause = MenuItem::with_id(
        app,
        "play_pause",
        "Play / Pause",
        true,
        None::<&str>,
    )?;
    let previous =
        MenuItem::with_id(app, "previous", "Previous", true, None::<&str>)?;
    let next = MenuItem::with_id(app, "next", "Next", true, None::<&str>)?;
    let toggle_window = MenuItem::with_id(
        app,
        "toggle_window",
        "Show / Hide Monochrome",
        true,
        None::<&str>,
    )?;

    let discord_enabled = app.state::<Discord>().is_enabled();
    let settings = app.state::<Settings>().get();

    let discord_item = CheckMenuItem::with_id(
        app,
        "discord_rpc",
        "Discord Rich Presence",
        true,
        discord_enabled,
        None::<&str>,
    )?;
    let close_item = CheckMenuItem::with_id(
        app,
        "close_to_tray",
        "Close to tray",
        true,
        settings.close_to_tray,
        None::<&str>,
    )?;
    let keys_item = CheckMenuItem::with_id(
        app,
        "media_keys",
        "Media keys",
        true,
        settings.media_keys,
        None::<&str>,
    )?;
    let login_item = CheckMenuItem::with_id(
        app,
        "system_browser_login",
        "Sign in via system browser",
        true,
        settings.system_browser_login,
        None::<&str>,
    )?;

    // Désactivée tant qu'aucune mise à jour n'est prête (voir updater.rs).
    let update_item = MenuItem::with_id(
        app,
        updater::MENU_ID,
        "No update ready",
        false,
        None::<&str>,
    )?;
    let quit_item = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;

    let separator_media = PredefinedMenuItem::separator(app)?;
    let separator_window = PredefinedMenuItem::separator(app)?;
    let separator_quit = PredefinedMenuItem::separator(app)?;

    let menu = Menu::with_items(
        app,
        &[
            &now_playing,
            &play_pause,
            &previous,
            &next,
            &separator_media,
            &toggle_window,
            &separator_window,
            &discord_item,
            &close_item,
            &keys_item,
            &login_item,
            &update_item,
            &separator_quit,
            &quit_item,
        ],
    )?;

    // La recherche de mise à jour ne tourne qu'en build release.
    #[cfg(not(debug_assertions))]
    updater::spawn_background_checks(
        app.handle().clone(),
        update_item.clone(),
    );

    let click_handle = app.handle().clone();

    let mut tray = TrayIconBuilder::with_id(TRAY_ID)
        .menu(&menu)
        .tooltip("Monochrome")
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| match event.id().as_ref() {
            "play_pause" => media::send_action(app, Action::PlayPause),
            "previous" => media::send_action(app, Action::Previous),
            "next" => media::send_action(app, Action::Next),
            "toggle_window" => toggle_main(app),

            "discord_rpc" => {
                let enabled = app.state::<Discord>().toggle();
                let _ = discord_item.set_checked(enabled);
            }

            "close_to_tray" => {
                let values = app
                    .state::<Settings>()
                    .update(|v| v.close_to_tray = !v.close_to_tray);
                let _ = close_item.set_checked(values.close_to_tray);
            }

            "media_keys" => {
                let values = app
                    .state::<Settings>()
                    .update(|v| v.media_keys = !v.media_keys);
                let _ = keys_item.set_checked(values.media_keys);

                // Hors du thread des événements : sous macOS l'enregistrement
                // des touches attend le thread principal.
                let app = app.clone();
                std::thread::spawn(move || media::sync_keys(&app));
            }

            "system_browser_login" => {
                let values = app.state::<Settings>().update(|v| {
                    v.system_browser_login = !v.system_browser_login
                });
                let _ = login_item.set_checked(values.system_browser_login);
            }

            updater::MENU_ID => updater::install_now(app, &update_item),

            "quit" => quit(app),

            _ => {}
        })
        .on_tray_icon_event(move |_tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main(&click_handle);
            }
        });

    // Sans icône par défaut on garde quand même le tray (icône vide)
    // plutôt que de planter au lancement.
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }

    tray.build(app)?;

    app.manage(TrayState {
        now_playing,
        play_pause,
    });

    Ok(())
}
