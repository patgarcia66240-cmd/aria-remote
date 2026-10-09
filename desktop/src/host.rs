//! L'hôte intégré : ce PC accepte d'être contrôlé (onglet « Cet appareil »). C'est le cœur de l'agent (`host-core`) qui tourne dans ce processus ;
//! la fenêtre lui donne ses ordres (consentement, arrêt, permissions) par les commandes `host_*` et lit son état par `host_state`.
//!
//! Même identité d'appareil et mêmes réglages que l'agent seul (`host_core::config::default_path`) : un PC déjà appairé le reste.
//! Un seul hôte par PC : `host_core::lock::InstanceLock` (l'agent seul le prend aussi).
use std::sync::Mutex;
use std::time::Duration;

use host_core::agent::{Agent, Options};
use host_core::ui::{Ui, UiCommand, UiShared, UiState};
use host_core::lock::InstanceLock;
use host_core::{capture, config, identity, input};
use tauri::async_runtime::JoinHandle;
use tokio::sync::mpsc::{self, UnboundedSender};

/// L'hôte arrête ses sessions proprement (« quit ») ; au-delà, on ne l'attend plus.
const STOP_TIMEOUT: Duration = Duration::from_secs(5);

struct Running {
    ui: Ui,
    commands: UnboundedSender<UiCommand>,
    task: JoinHandle<()>,
    _lock: InstanceLock,
}

#[derive(Default)]
pub struct Host {
    running: Mutex<Option<Running>>,
}

impl Host {
    /// Vrai tant que l'hôte tourne (et que son canal d'ordres est ouvert).
    pub fn is_running(&self) -> bool {
        self.running.lock().map(|r| r.as_ref().is_some_and(|r| !r.commands.is_closed())).unwrap_or(false)
    }

    pub fn start(&self, version: &str) -> Result<(), String> {
        let mut running = self.running.lock().map_err(|_| "état de l'hôte indisponible".to_string())?;
        if running.as_ref().is_some_and(|r| !r.commands.is_closed()) {
            return Ok(());
        }
        *running = None;
        let path = config::default_path();
        let (host_config, host_identity) = config::load_or_create(&path, None).map_err(|e| format!("{e:#}"))?;
        let lock = InstanceLock::take(&path)?;
        let server = host_config.server.clone().unwrap_or_default();
        let (commands, receiver) = mpsc::unbounded_channel();
        let ui = UiShared::new(
            commands.clone(),
            UiState {
                version: version.to_string(),
                device_name: host_config.name.clone(),
                device_id: host_config.device_id.clone(),
                fingerprint: identity::sha256_hex(&host_identity.public_key())[..16].to_string(),
                server: server.clone(),
                link: if server.is_empty() { "setup".into() } else { "connecting".into() },
                ..Default::default()
            },
        );
        let options = Options {
            server,
            api_key: host_config.api_key.clone().unwrap_or_default(),
            allow: input::parse_allow(host_config.allow.as_deref().unwrap_or("")),
            auto_accept: false,
            screens: capture::screen::default_screens(),
            input: Box::new(input::default_input),
            ui: Some(ui.clone()),
            config_path: path,
        };
        let failure_ui = ui.clone();
        let task = tauri::async_runtime::spawn(async move {
            if let Err(error) = Agent::new(options, host_config, host_identity, receiver).run().await {
                failure_ui.update(|state| {
                    state.link = "error".into();
                    state.link_detail = format!("{error:#}");
                });
            }
        });
        *running = Some(Running { ui, commands, task, _lock: lock });
        Ok(())
    }

    /// Arrête l'hôte : la session en cours est coupée, le serveur voit l'appareil hors ligne.
    pub async fn stop(&self) {
        let running = self.running.lock().ok().and_then(|mut r| r.take());
        if let Some(Running { commands, task, .. }) = running {
            let _ = commands.send(UiCommand::Quit);
            if tokio::time::timeout(STOP_TIMEOUT, task).await.is_err() {
                eprintln!("[hôte] arrêt trop long : abandonné");
            }
        }
    }

    /// État à afficher. `visible` : la fenêtre est ouverte et visible, c'est alors elle qui demande l'accord (sinon une fenêtre système s'ouvre).
    pub fn state(&self, visible: bool) -> Option<UiState> {
        let running = self.running.lock().ok()?;
        let running = running.as_ref()?;
        if visible {
            running.ui.mark_visible();
        }
        Some(running.ui.snapshot())
    }

    pub fn send(&self, command: UiCommand) -> Result<(), String> {
        let running = self.running.lock().map_err(|_| "état de l'hôte indisponible".to_string())?;
        match running.as_ref() {
            Some(r) if r.ui.send(command) => Ok(()),
            _ => Err("L'hôte n'est pas démarré.".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stopped_host_has_no_state_and_refuses_orders() {
        let host = Host::default();
        assert!(!host.is_running());
        assert!(host.state(true).is_none());
        assert!(host.send(UiCommand::StopSession).is_err());
    }
}
