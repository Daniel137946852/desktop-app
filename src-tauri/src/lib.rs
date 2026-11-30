use byteorder::{LittleEndian, ReadBytesExt, WriteBytesExt};
use serde_json::{json, Value};
use std::{
    io::{Read, Write},
    sync::{Mutex, MutexGuard},
};
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    Manager, State, WebviewUrl, WebviewWindowBuilder,
};

mod updater;

#[cfg(target_os = "windows")]
use std::fs::OpenOptions;

#[cfg(not(target_os = "windows"))]
use std::os::unix::net::UnixStream;

const CLIENT_ID: &str = "1534975256723456110";

#[cfg(target_os = "windows")]
type DiscordStream = std::fs::File;

#[cfg(not(target_os = "windows"))]
type DiscordStream = std::os::unix::net::UnixStream;

/// Verrouille un `Mutex` même s'il a été empoisonné par un panic ailleurs.
/// Un état Discord un peu périmé vaut mieux qu'un crash en cascade de l'app.
pub(crate) fn lock_or_recover<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub struct DiscordIPC {
    pipe: DiscordStream,
}

pub struct DiscordState {
    pub client: Mutex<Option<DiscordIPC>>,
    pub enabled: Mutex<bool>,
}

impl DiscordState {
    pub fn new() -> Self {
        let client = DiscordIPC::connect().ok();

        if client.is_some() {
            println!("discord RPC connected");
        } else {
            println!("discord RPC unavailable");
        }

        Self {
            client: Mutex::new(client),
            enabled: Mutex::new(true),
        }
    }
}

impl DiscordIPC {
    fn connect() -> Result<Self, Box<dyn std::error::Error>> {
        for i in 0..10 {
            #[cfg(target_os = "windows")]
            let pipe = {
                let path = format!(r"\\.\pipe\discord-ipc-{}", i);

                OpenOptions::new()
                    .read(true)
                    .write(true)
                    .open(path)
            };

            #[cfg(not(target_os = "windows"))]
            let pipe = {
                let path = if cfg!(target_os = "macos") {
                    format!(
                        "{}/Library/Application Support/discord/ipc-{}",
                        std::env::var("HOME")?,
                        i
                    )
                } else {
                    format!("/tmp/discord-ipc-{}", i)
                };

                UnixStream::connect(path)
            };

            if let Ok(mut pipe) = pipe {
                let handshake = json!({
                    "v": 1,
                    "client_id": CLIENT_ID
                });

                write_frame(
                    &mut pipe,
                    0,
                    handshake.to_string().as_bytes(),
                )?;

                read_frame(&mut pipe)?;

                return Ok(Self { pipe });
            }
        }

        Err("discord pipe not found".into())
    }

    pub fn update(
        &mut self,
        title: String,
        artist: String,
        artwork: String,
        position: f64,
        duration: f64,
        playing: bool,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let now = chrono::Utc::now().timestamp();

        let mut activity = json!({
            "type": 2,
            "details": title,
            "state": artist,
            "assets": {
                "large_image": artwork,
                "small_image": "monochrome",
                "small_text": "Monochrome"
            },
            "buttons": [
                "Listen on Monochrome"
            ]
        });

        if playing {
            let start = now - position.floor() as i64;
            let end = start + duration.floor() as i64;

            activity["timestamps"] = json!({
                "start": start,
                "end": end
            });
        }

        let payload = json!({
            "cmd": "SET_ACTIVITY",
            "args": {
                "pid": std::process::id(),
                "activity": activity
            },
            "nonce": format!("{}", now)
        });

        write_frame(
            &mut self.pipe,
            1,
            payload.to_string().as_bytes(),
        )?;

        read_frame(&mut self.pipe)?;

        Ok(())
    }
}

fn write_frame<T: Write>(
    pipe: &mut T,
    opcode: u32,
    data: &[u8],
) -> Result<(), Box<dyn std::error::Error>> {
    let mut header = Vec::new();

    header.write_u32::<LittleEndian>(opcode)?;
    header.write_u32::<LittleEndian>(data.len() as u32)?;

    pipe.write_all(&header)?;
    pipe.write_all(data)?;

    Ok(())
}

fn read_frame<T: Read>(
    pipe: &mut T,
) -> Result<Value, Box<dyn std::error::Error>> {
    let mut header = [0u8; 8];

    pipe.read_exact(&mut header)?;

    let mut cursor = std::io::Cursor::new(header);

    cursor.read_u32::<LittleEndian>()?;

    let length = cursor.read_u32::<LittleEndian>()?;

    let mut data = vec![0u8; length as usize];

    pipe.read_exact(&mut data)?;

    Ok(serde_json::from_slice(&data)?)
}

pub fn update_song(
    state: &DiscordState,
    title: String,
    artist: String,
    artwork: String,
    position: f64,
    duration: f64,
    playing: bool,
) {
    {
        let enabled = lock_or_recover(&state.enabled);

        if !*enabled {
            return;
        }
    }

    if !playing {
        clear_activity(state);
        return;
    }

    let mut lock = lock_or_recover(&state.client);

    if let Some(client) = lock.as_mut() {
        if let Err(e) = client.update(
            title,
            artist,
            artwork,
            position,
            duration,
            playing,
        ) {
            println!("discord update failed: {}", e);
        }
    }
}

pub fn clear_activity(state: &DiscordState) {
    let mut lock = lock_or_recover(&state.client);

    if let Some(client) = lock.as_mut() {
        let payload = json!({
            "cmd": "SET_ACTIVITY",
            "args": {
                "pid": std::process::id(),
                "activity": null
            },
            "nonce": format!(
                "{}",
                chrono::Utc::now().timestamp()
            )
        });

        if let Err(e) = write_frame(
            &mut client.pipe,
            1,
            payload.to_string().as_bytes(),
        ) {
            println!(
                "Failed clearing Discord RPC: {}",
                e
            );
        }

        let _ = read_frame(&mut client.pipe);
    }
}

#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

#[tauri::command]
fn discord_update_song(
    title: String,
    artist: String,
    artwork: String,
    position: f64,
    duration: f64,
    playing: bool,
    state: State<DiscordState>,
) {
    update_song(
        &state,
        title,
        artist,
        artwork,
        position,
        duration,
        playing,
    );
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .manage(DiscordState::new())
        .manage(updater::PendingUpdate::default())
        .invoke_handler(tauri::generate_handler![
            greet,
            discord_update_song
        ])
        .setup(|app| {
            let window_handle = app.handle().clone();

            WebviewWindowBuilder::new(
                app,
                "main",
                WebviewUrl::App("index.html".into()),
            )
            .title("Monochrome Desktop")
            .resizable(true)
            .maximized(true)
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
                "Disable Discord RPC",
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
                            let state =
                                app.state::<DiscordState>();

                            let mut enabled =
                                lock_or_recover(&state.enabled);

                            *enabled = !*enabled;

                            if *enabled {
                                let _ = toggle_rpc_clone
                                    .set_text(
                                        "Disable Discord RPC"
                                    );

                                println!(
                                    "discord RPC enabled"
                                );
                            } else {
                                let _ = toggle_rpc_clone
                                    .set_text(
                                        "Enable Discord RPC"
                                    );

                                clear_activity(&state);

                                println!(
                                    "discord RPC disabled"
                                );
                            }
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
