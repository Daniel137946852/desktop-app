//! Discord Rich Presence.
//!
//! Un thread dédié possède la connexion IPC avec Discord. Les commandes Tauri
//! ne font qu'envoyer un message dans un canal : elles ne bloquent donc jamais
//! l'interface, même si Discord ne répond pas.
//!
//! Par rapport à l'ancienne version :
//! - le frontend appelle enfin les commandes (voir `desktop/discord-bridge.js`) ;
//! - le bouton est au format attendu par Discord (`{ label, url }`) ;
//! - la connexion se fait à la demande et se refait toute seule si Discord est
//!   lancé après l'app ou redémarre ;
//! - l'état « en pause » est affiché, puis effacé au bout de 5 minutes ;
//! - les chemins du socket sont corrects sous macOS et Linux (Flatpak, Snap) ;
//! - le réglage activé/désactivé du menu du tray est mémorisé.

use std::{
    error::Error,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
        Mutex,
    },
    time::{Duration, Instant},
};

use byteorder::{LittleEndian, ReadBytesExt, WriteBytesExt};
use serde_json::{json, Value};
use tauri::State;

use crate::lock_or_recover;

type BoxError = Box<dyn Error>;

const CLIENT_ID: &str = "1534975256723456110";

const OP_HANDSHAKE: u32 = 0;
const OP_FRAME: u32 = 1;
const OP_CLOSE: u32 = 2;
const OP_PING: u32 = 3;
const OP_PONG: u32 = 4;

/// Une réponse Discord n'a jamais besoin d'approcher cette taille.
const MAX_FRAME: usize = 1 << 20;

/// Délai de lecture/écriture sur le socket (Unix seulement : pas disponible
/// sur les tubes nommés Windows).
#[cfg(not(windows))]
const IO_TIMEOUT: Duration = Duration::from_secs(5);

/// Pause entre deux tentatives de connexion quand Discord n'est pas là.
const RECONNECT_DELAY: Duration = Duration::from_secs(15);

/// Le thread se réveille au moins à cette fréquence.
const TICK: Duration = Duration::from_secs(5);

/// Réémission de l'activité affichée : détecte un Discord redémarré.
const REFRESH_EVERY: Duration = Duration::from_secs(60);

/// En pause depuis plus longtemps que ça : on efface la présence.
const PAUSE_CLEAR_AFTER: Duration = Duration::from_secs(5 * 60);

const BUTTON_LABEL: &str = "Listen on Monochrome";
const BUTTON_URL: &str = "https://monochrome.tf/";

/// Nom de l'image uploadée dans l'application Discord (fallback sans pochette).
const FALLBACK_IMAGE: &str = "monochrome";

#[cfg(windows)]
type Stream = std::fs::File;

#[cfg(not(windows))]
type Stream = std::os::unix::net::UnixStream;

#[derive(Clone, Debug, PartialEq)]
struct Track {
    title: String,
    artist: String,
    artwork: String,
    position: f64,
    duration: f64,
    playing: bool,
}

enum Msg {
    Update(Track),
    Clear,
    SetEnabled(bool),
}

/// État partagé (`app.manage(...)` dans `lib.rs`).
pub struct Discord {
    tx: Mutex<Sender<Msg>>,
    enabled: AtomicBool,
    /// Fichier dont la présence signifie « désactivé » (mémorisé entre deux lancements).
    flag_file: Option<PathBuf>,
}

impl Discord {
    pub fn start(flag_file: Option<PathBuf>) -> Self {
        let enabled = !flag_file.as_ref().is_some_and(|path| path.exists());
        let (tx, rx) = mpsc::channel();

        let spawned = std::thread::Builder::new()
            .name("discord-rpc".into())
            .spawn(move || run(rx, enabled));

        if let Err(e) = spawned {
            eprintln!("discord: impossible de démarrer le thread: {e}");
        }

        Self {
            tx: Mutex::new(tx),
            enabled: AtomicBool::new(enabled),
            flag_file,
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    /// Inverse l'état, le mémorise, et rend le nouvel état.
    pub fn toggle(&self) -> bool {
        let enabled = !self.enabled.fetch_xor(true, Ordering::Relaxed);

        self.send(Msg::SetEnabled(enabled));

        if let Some(path) = &self.flag_file {
            if let Err(e) = persist(path, enabled) {
                eprintln!("discord: réglage non mémorisé: {e}");
            }
        }

        enabled
    }

    fn update(&self, track: Track) {
        if self.is_enabled() {
            self.send(Msg::Update(track));
        }
    }

    fn clear(&self) {
        self.send(Msg::Clear);
    }

    fn send(&self, msg: Msg) {
        // Échec seulement si le thread est mort : rien d'utile à faire.
        let _ = lock_or_recover(&self.tx).send(msg);
    }
}

fn persist(path: &Path, enabled: bool) -> std::io::Result<()> {
    if enabled {
        match std::fs::remove_file(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    } else {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, b"disabled")
    }
}

#[tauri::command]
pub fn discord_update_song(
    title: String,
    artist: String,
    artwork: String,
    position: f64,
    duration: f64,
    playing: bool,
    discord: State<'_, Discord>,
) {
    discord.update(Track {
        title,
        artist,
        artwork,
        position,
        duration,
        playing,
    });
}

#[tauri::command]
pub fn discord_clear_activity(discord: State<'_, Discord>) {
    discord.clear();
}

/// Ce que l'utilisateur écoute, avec le début du morceau figé à la réception
/// (le calcul reste donc exact même si la connexion à Discord arrive plus tard).
struct Want {
    track: Track,
    /// Timestamp Unix, en secondes, du début du morceau.
    start: i64,
}

fn run(rx: Receiver<Msg>, mut enabled: bool) {
    let mut client: Option<Ipc> = None;
    let mut last: Option<Want> = None;
    let mut sent: Option<Track> = None;
    let mut refreshed = Instant::now();
    let mut next_connect = Instant::now();
    let mut paused_since: Option<Instant> = None;

    loop {
        let first = match rx.recv_timeout(TICK) {
            Ok(msg) => Some(msg),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return,
        };

        // Plusieurs messages en attente (Discord lent) : seul le dernier état compte.
        for msg in first.into_iter().chain(rx.try_iter()) {
            match msg {
                Msg::Update(track) => {
                    let start = chrono::Utc::now().timestamp()
                        - track.position.max(0.0).floor() as i64;
                    last = Some(Want { track, start });
                }
                Msg::Clear => last = None,
                Msg::SetEnabled(value) => enabled = value,
            }
        }

        let paused_too_long = match &last {
            Some(want) if !want.track.playing => {
                paused_since
                    .get_or_insert_with(Instant::now)
                    .elapsed()
                    >= PAUSE_CLEAR_AFTER
            }
            _ => {
                paused_since = None;
                false
            }
        };

        let wanted = if enabled && !paused_too_long {
            last.as_ref()
        } else {
            None
        };

        let due_refresh = sent.as_ref().is_some_and(|track| track.playing)
            && refreshed.elapsed() >= REFRESH_EVERY;

        if wanted.map(|want| &want.track) == sent.as_ref() && !due_refresh {
            continue;
        }

        match wanted {
            Some(want) => {
                if !ensure_connected(&mut client, &mut next_connect) {
                    continue;
                }

                let Some(ipc) = client.as_mut() else {
                    continue;
                };

                match ipc.set_activity(Some(activity(want))) {
                    Ok(()) => {
                        sent = Some(want.track.clone());
                        refreshed = Instant::now();
                    }
                    Err(e) => {
                        eprintln!("discord: mise à jour impossible: {e}");
                        client = None;
                        // Rien n'est affiché : on retentera (connexion comprise).
                        sent = None;
                        next_connect = Instant::now() + RECONNECT_DELAY;
                    }
                }
            }

            None => {
                if let Some(ipc) = client.as_mut() {
                    if let Err(e) = ipc.set_activity(None) {
                        eprintln!("discord: effacement impossible: {e}");
                        client = None;
                    }
                }

                sent = None;
            }
        }
    }
}

fn ensure_connected(client: &mut Option<Ipc>, next_connect: &mut Instant) -> bool {
    if client.is_some() {
        return true;
    }

    if Instant::now() < *next_connect {
        return false;
    }

    match Ipc::connect() {
        Ok(ipc) => {
            *client = Some(ipc);
            true
        }
        Err(_) => {
            // Discord n'est pas lancé : cas normal, pas de bruit dans les logs.
            *next_connect = Instant::now() + RECONNECT_DELAY;
            false
        }
    }
}

/// Discord refuse les textes de moins de 2 caractères et de plus de 128.
fn clip(text: &str) -> Option<String> {
    let text: String = text.trim().chars().take(128).collect();

    match text.chars().count() {
        0 => None,
        1 => Some(format!("{text}\u{200B}")),
        _ => Some(text),
    }
}

fn activity(want: &Want) -> Value {
    let track = &want.track;

    // Discord n'affiche que des pochettes en https.
    let has_artwork = track.artwork.starts_with("https://");
    let large_image = if has_artwork {
        track.artwork.as_str()
    } else {
        FALLBACK_IMAGE
    };
    let label = if track.playing { "Monochrome" } else { "Paused" };

    let mut assets = json!({ "large_image": large_image });
    if has_artwork {
        assets["small_image"] = json!(FALLBACK_IMAGE);
        assets["small_text"] = json!(label);
    } else {
        assets["large_text"] = json!(label);
    }

    let mut activity = json!({
        "type": 2,
        "details": clip(&track.title).unwrap_or_else(|| "Monochrome".to_string()),
        "assets": assets,
        "buttons": [{ "label": BUTTON_LABEL, "url": BUTTON_URL }],
    });

    if let Some(artist) = clip(&track.artist) {
        activity["state"] = json!(artist);
    }

    if track.playing {
        activity["timestamps"] = if track.duration.is_finite() && track.duration > 0.0 {
            json!({ "start": want.start, "end": want.start + track.duration.floor() as i64 })
        } else {
            json!({ "start": want.start })
        };
    }

    activity
}

struct Ipc {
    pipe: Stream,
    nonce: u64,
}

impl Ipc {
    fn connect() -> Result<Self, BoxError> {
        for index in 0..10 {
            for path in socket_paths(index) {
                let Ok(stream) = open(&path) else {
                    continue;
                };

                if let Ok(ipc) = Self::handshake(stream) {
                    return Ok(ipc);
                }
            }
        }

        Err("discord socket not found".into())
    }

    fn handshake(mut pipe: Stream) -> Result<Self, BoxError> {
        let hello = json!({ "v": 1, "client_id": CLIENT_ID });
        write_frame(&mut pipe, OP_HANDSHAKE, hello.to_string().as_bytes())?;

        // Réponse « READY » (ou fermeture si Discord refuse).
        let (opcode, _) = read_frame(&mut pipe)?;
        if opcode == OP_CLOSE {
            return Err("discord refused the handshake".into());
        }

        Ok(Self { pipe, nonce: 0 })
    }

    /// `None` efface l'activité.
    fn set_activity(&mut self, activity: Option<Value>) -> Result<(), BoxError> {
        self.nonce += 1;

        let payload = json!({
            "cmd": "SET_ACTIVITY",
            "args": {
                "pid": std::process::id(),
                "activity": activity,
            },
            "nonce": self.nonce.to_string(),
        });

        write_frame(&mut self.pipe, OP_FRAME, payload.to_string().as_bytes())?;

        loop {
            let (opcode, value) = read_frame(&mut self.pipe)?;

            match opcode {
                OP_PING => {
                    write_frame(&mut self.pipe, OP_PONG, value.to_string().as_bytes())?;
                }
                OP_CLOSE => return Err("discord closed the connection".into()),
                _ => {
                    // Une activité refusée n'est pas une panne de connexion :
                    // on le note et on garde la connexion.
                    if value["evt"] == "ERROR" {
                        let reason = value["data"]["message"].as_str().unwrap_or("unknown");
                        eprintln!("discord: activité refusée: {reason}");
                    }

                    return Ok(());
                }
            }
        }
    }
}

#[cfg(windows)]
fn socket_paths(index: u32) -> Vec<PathBuf> {
    vec![PathBuf::from(format!(r"\\.\pipe\discord-ipc-{index}"))]
}

#[cfg(not(windows))]
fn socket_paths(index: u32) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();

    for var in ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"] {
        if let Some(dir) = std::env::var_os(var) {
            let dir = PathBuf::from(dir);

            if var == "XDG_RUNTIME_DIR" {
                // Discord installé en Flatpak ou en Snap.
                dirs.push(dir.join("app/com.discordapp.Discord"));
                dirs.push(dir.join("snap.discord"));
            }

            dirs.push(dir);
        }
    }

    dirs.push(PathBuf::from("/tmp"));

    dirs.into_iter()
        .map(|dir| dir.join(format!("discord-ipc-{index}")))
        .collect()
}

#[cfg(windows)]
fn open(path: &Path) -> std::io::Result<Stream> {
    std::fs::OpenOptions::new().read(true).write(true).open(path)
}

#[cfg(not(windows))]
fn open(path: &Path) -> std::io::Result<Stream> {
    let stream = Stream::connect(path)?;
    stream.set_read_timeout(Some(IO_TIMEOUT))?;
    stream.set_write_timeout(Some(IO_TIMEOUT))?;
    Ok(stream)
}

fn write_frame<T: Write>(pipe: &mut T, opcode: u32, data: &[u8]) -> Result<(), BoxError> {
    // Un seul write : une trame ne doit jamais partir en deux morceaux.
    let mut frame = Vec::with_capacity(8 + data.len());

    frame.write_u32::<LittleEndian>(opcode)?;
    frame.write_u32::<LittleEndian>(data.len() as u32)?;
    frame.extend_from_slice(data);

    pipe.write_all(&frame)?;
    pipe.flush()?;

    Ok(())
}

fn read_frame<T: Read>(pipe: &mut T) -> Result<(u32, Value), BoxError> {
    let mut header = [0u8; 8];
    pipe.read_exact(&mut header)?;

    let mut cursor = std::io::Cursor::new(header);
    let opcode = cursor.read_u32::<LittleEndian>()?;
    let length = cursor.read_u32::<LittleEndian>()? as usize;

    if length > MAX_FRAME {
        return Err("discord frame too large".into());
    }

    let mut data = vec![0u8; length];
    pipe.read_exact(&mut data)?;

    Ok((opcode, serde_json::from_slice(&data).unwrap_or(Value::Null)))
}
