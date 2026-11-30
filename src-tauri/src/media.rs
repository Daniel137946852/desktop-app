//! Contrôle de la lecture depuis l'extérieur de la page : menu du tray et
//! touches multimédia du clavier.
//!
//! L'application web n'expose aucune API de contrôle. Le script
//! `desktop/media-bridge.js` en fournit une (`window.__monochromeDesktop.media`)
//! qui clique sur les vrais boutons du lecteur ; Rust l'appelle par `eval`.

use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex,
};

use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{
    Code, GlobalShortcutExt, Shortcut, ShortcutEvent, ShortcutState,
};

use crate::{lock_or_recover, settings::Settings};

#[derive(Clone, Copy)]
pub enum Action {
    PlayPause,
    Next,
    Previous,
}

impl Action {
    /// Nom attendu par `media-bridge.js`.
    fn js_name(self) -> &'static str {
        match self {
            Action::PlayPause => "playpause",
            Action::Next => "next",
            Action::Previous => "previous",
        }
    }
}

const KEYS: [(Code, Action); 3] = [
    (Code::MediaPlayPause, Action::PlayPause),
    (Code::MediaTrackNext, Action::Next),
    (Code::MediaTrackPrevious, Action::Previous),
];

/// Envoie une commande de lecture à la page.
pub fn send_action(app: &AppHandle, action: Action) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };

    let js = format!(
        "window.__monochromeDesktop && window.__monochromeDesktop.media('{}');",
        action.js_name()
    );

    if let Err(e) = window.eval(js) {
        eprintln!("media: commande non transmise: {e}");
    }
}

/// État partagé (`.manage(...)` dans `lib.rs`).
#[derive(Default)]
pub struct Keys {
    /// Un morceau est chargé dans le lecteur.
    loaded: AtomicBool,
    /// Les touches sont actuellement enregistrées auprès du système.
    registered: Mutex<bool>,
}

/// Appelée par le plugin à chaque appui sur une touche enregistrée.
pub fn on_shortcut(app: &AppHandle, shortcut: &Shortcut, event: ShortcutEvent) {
    if !matches!(event.state(), ShortcutState::Pressed) {
        return;
    }

    if let Some((_, action)) = KEYS.iter().find(|(code, _)| *code == shortcut.key) {
        send_action(app, *action);
    }
}

/// Indique si un morceau est chargé, puis ajuste les touches.
pub fn set_track_loaded(app: &AppHandle, loaded: bool) {
    app.state::<Keys>().loaded.store(loaded, Ordering::Relaxed);
    sync_keys(app);
}

/// Les touches ne sont prises au système que si le réglage est actif **et**
/// qu'un morceau est chargé : tant que rien n'a été lancé dans Monochrome,
/// elles restent à l'application qui jouait avant (navigateur, autre lecteur).
///
/// À appeler hors du thread principal : sous macOS l'enregistrement attend
/// le thread principal.
pub fn sync_keys(app: &AppHandle) {
    let keys = app.state::<Keys>();
    let wanted = app.state::<Settings>().get().media_keys
        && keys.loaded.load(Ordering::Relaxed);

    let mut registered = lock_or_recover(&keys.registered);
    if wanted == *registered {
        return;
    }

    let shortcuts = app.global_shortcut();

    for (code, _) in KEYS {
        let shortcut = Shortcut::new(None, code);

        if wanted {
            // Échoue si une autre application détient déjà la touche : normal.
            if let Err(e) = shortcuts.register(shortcut) {
                eprintln!("media: touche {code:?} non enregistrée: {e}");
            }
        } else {
            let _ = shortcuts.unregister(shortcut);
        }
    }

    *registered = wanted;
}
