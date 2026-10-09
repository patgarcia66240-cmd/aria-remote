//! ARIA Remote Desktop : le contrôleur autonome.
//!
//! Réglages (serveur + clé) et relais des appels vers le serveur de rendez-vous. La liste des appareils, l'appairage et la session
//! (écran distant, souris, clavier, WebRTC) tournent dans la fenêtre (web/), qui passe par `api_request`.
//! Le presse-papiers local et l'enregistrement des captures passent aussi par ici (la fenêtre n'a pas accès au système de fichiers).
mod client;
mod config;
mod files;
mod host;

use client::Client;
use config::Config;
use host::Host;
use host_core::ui::{UiCommand, UiState};
use tauri::{Manager, State};
use serde::Serialize;
use serde_json::Value;

/// Même limite que l'agent : un texte plus gros n'est ni envoyé ni reçu.
const CLIPBOARD_MAX_BYTES: usize = 256 * 1024;

#[derive(Serialize)]
struct Settings {
    server: String,
    configured: bool,
    host_enabled: bool,
}

#[tauri::command]
fn app_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Ce que l'interface a le droit de savoir : l'adresse, et seulement si une clé est enregistrée (jamais la clé elle-même).
#[tauri::command]
fn load_settings() -> Settings {
    let config = config::load();
    Settings { configured: config.configured(), host_enabled: config.host_enabled, server: config.server }
}

/// Teste la connexion avec ces réglages, puis les enregistre. Une clé vide garde la clé déjà enregistrée.
#[tauri::command]
async fn save_settings(server: String, key: String) -> Result<Settings, String> {
    let current = config::load();
    let key = if key.trim().is_empty() { current.key } else { key.trim().to_string() };
    let server = client::normalize_server(&server)?;
    Client::new(&server, &key)?.status().await?;
    let config = Config { server, key, host_enabled: current.host_enabled };
    config::save(&config)?;
    Ok(Settings { configured: true, host_enabled: config.host_enabled, server: config.server })
}

fn saved_client() -> Result<Client, String> {
    let config = config::load();
    if !config.configured() {
        return Err("Renseigne d'abord le serveur et la clé dans les réglages.".into());
    }
    Client::new(&config.server, &config.key)
}

/// Relais des appels du contrôleur vers le serveur de rendez-vous : la clé reste ici, la fenêtre ne la voit jamais.
#[tauri::command]
async fn api_request(method: String, path: String, body: Option<Value>) -> Result<Value, String> {
    saved_client()?.request(&method, &path, body).await
}

/// Texte du presse-papiers local (None s'il n'y en a pas ou s'il est trop gros pour être partagé).
#[tauri::command]
fn clipboard_read() -> Option<String> {
    let text = arboard::Clipboard::new().ok()?.get_text().ok()?;
    (text.len() <= CLIPBOARD_MAX_BYTES).then_some(text)
}

/// Met du texte dans le presse-papiers local (texte venu de l'appareil contrôlé).
#[tauri::command]
fn clipboard_write(text: String) -> Result<(), String> {
    if text.len() > CLIPBOARD_MAX_BYTES {
        return Err("Texte trop gros pour le presse-papiers.".into());
    }
    arboard::Clipboard::new().and_then(|mut clipboard| clipboard.set_text(text)).map_err(|_| "Presse-papiers indisponible.".to_string())
}

/// Enregistre une capture d'écran (PNG en base64) dans le dossier Images ; renvoie le chemin du fichier. Le nom est fabriqué ici, jamais choisi par la fenêtre.
#[tauri::command]
fn save_capture(png_base64: String, device: String) -> Result<String, String> {
    let bytes = files::decode_png(&png_base64)?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let path = files::save_png(&files::captures_dir(), &files::capture_filename(&device, now), &bytes)?;
    Ok(path.display().to_string())
}

// --- Hôte : ce PC accepte d'être contrôlé (host.rs) -----------------------------------------------------------------------

/// Active ou désactive l'hôte, et retient le choix pour le prochain lancement. Désactiver coupe la session en cours.
#[tauri::command]
async fn host_set_enabled(host: State<'_, Host>, enabled: bool) -> Result<(), String> {
    if enabled {
        host.start(env!("CARGO_PKG_VERSION"))?;
    } else {
        host.stop().await;
    }
    let mut config = config::load();
    config.host_enabled = enabled;
    config::save(&config)
}

/// État de l'hôte (None s'il est désactivé). `visible` : la fenêtre est visible, donc c'est elle qui demande l'accord.
#[tauri::command]
fn host_state(host: State<'_, Host>, visible: bool) -> Option<UiState> {
    host.state(visible)
}

#[tauri::command]
fn host_consent(host: State<'_, Host>, session_id: String, accept: bool) -> Result<(), String> {
    host.send(UiCommand::Consent { session_id, accept })
}

#[tauri::command]
fn host_stop_session(host: State<'_, Host>) -> Result<(), String> {
    host.send(UiCommand::StopSession)
}

#[tauri::command]
fn host_allow(host: State<'_, Host>, mouse: bool, keyboard: bool) -> Result<(), String> {
    host.send(UiCommand::SetAllow { mouse, keyboard })
}

/// Adresse du serveur et clé d'ACCÈS DE L'AGENT (différente de la clé du contrôleur) pour déclarer ce PC.
#[tauri::command]
fn host_configure(host: State<'_, Host>, server: String, api_key: String) -> Result<(), String> {
    host.send(UiCommand::Configure { server, api_key })
}

#[tauri::command]
fn host_new_pairing_code(host: State<'_, Host>) -> Result<(), String> {
    host.send(UiCommand::NewPairingCode)
}

/// Quitte vraiment l'application (fermer la fenêtre ne fait que la réduire tant que l'hôte tourne).
#[tauri::command]
async fn quit_app(app: tauri::AppHandle, host: State<'_, Host>) -> Result<(), String> {
    host.stop().await;
    app.exit(0);
    Ok(())
}

pub fn run() {
    tauri::Builder::default()
        .manage(Host::default())
        .setup(|app| {
            if config::load().host_enabled {
                if let Err(error) = app.state::<Host>().start(env!("CARGO_PKG_VERSION")) {
                    eprintln!("[hôte] démarrage impossible : {error}");
                }
            }
            Ok(())
        })
        // L'hôte ne doit jamais tourner caché : tant qu'il est actif, fermer la fenêtre la RÉDUIT (elle reste dans la barre des tâches,
        // d'où la personne peut couper la session). Pour quitter vraiment : désactiver l'hôte, ou « Quitter » dans l'onglet « Cet appareil ».
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.state::<Host>().is_running() {
                    api.prevent_close();
                    let _ = window.minimize();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            app_version, load_settings, save_settings, api_request, clipboard_read, clipboard_write, save_capture,
            host_set_enabled, host_state, host_consent, host_stop_session, host_allow, host_configure, host_new_pairing_code, quit_app
        ])
        .run(tauri::generate_context!())
        .expect("échec du démarrage d'ARIA Remote Desktop");
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_is_the_cargo_version() {
        assert_eq!(super::app_version(), env!("CARGO_PKG_VERSION"));
    }
}
