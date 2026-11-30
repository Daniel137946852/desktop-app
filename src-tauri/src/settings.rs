//! Réglages propres à l'application desktop, mémorisés dans
//! `desktop-settings.json` (dossier de configuration de l'app).
//!
//! Le réglage Discord a son propre fichier (voir discord.rs) : il existait
//! avant ce module et reste tel quel pour ne pas perdre le choix déjà fait.

use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};

use serde::{Deserialize, Serialize};

use crate::lock_or_recover;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Values {
    /// La croix de la fenêtre la cache au lieu de quitter (la musique continue).
    pub close_to_tray: bool,
    /// Les touches multimédia du clavier pilotent Monochrome.
    pub media_keys: bool,
    /// La connexion Google / GitHub / Discord passe par le navigateur du système
    /// (voir auth.rs). Décocher pour revenir au comportement d'origine.
    pub system_browser_login: bool,
}

impl Default for Values {
    fn default() -> Self {
        Self {
            close_to_tray: true,
            media_keys: true,
            system_browser_login: true,
        }
    }
}

/// État partagé (`app.manage(...)` dans `lib.rs`).
pub struct Settings {
    path: Option<PathBuf>,
    values: Mutex<Values>,
}

impl Settings {
    /// Un fichier absent ou illisible donne simplement les valeurs par défaut.
    pub fn load(path: Option<PathBuf>) -> Self {
        let values = path
            .as_ref()
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|bytes| serde_json::from_slice::<Values>(&bytes).ok())
            .unwrap_or_default();

        Self {
            path,
            values: Mutex::new(values),
        }
    }

    pub fn get(&self) -> Values {
        *lock_or_recover(&self.values)
    }

    /// Applique le changement, le mémorise, et rend les nouvelles valeurs.
    pub fn update(&self, change: impl FnOnce(&mut Values)) -> Values {
        let values = {
            let mut guard = lock_or_recover(&self.values);
            change(&mut guard);
            *guard
        };

        if let Some(path) = &self.path {
            if let Err(e) = save(path, &values) {
                eprintln!("settings: réglages non mémorisés: {e}");
            }
        }

        values
    }
}

fn save(path: &Path, values: &Values) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }

    std::fs::write(path, serde_json::to_vec_pretty(values)?)
}
