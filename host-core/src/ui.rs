//! État affiché par la fenêtre de l'hôte et ordres qu'elle lui donne. Indépendant de la fenêtre elle-même (page web locale de l'agent, fenêtre Tauri) :
//! l'hôte publie son état dans `UiShared` et reçoit les ordres sur le canal `UiCommand`.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tokio::sync::mpsc::UnboundedSender;

const MAX_EVENTS: usize = 12;
/// La fenêtre est « vue » si elle a interrogé l'hôte il y a moins de 3 s en se disant visible (les onglets cachés ralentissent leurs minuteries).
const VISIBLE_WITHIN: Duration = Duration::from_secs(3);

/// Ordres donnés par la fenêtre à l'agent.
#[derive(Debug, PartialEq)]
pub enum UiCommand {
    Consent { session_id: String, accept: bool },
    StopSession,
    SetAllow { mouse: bool, keyboard: bool },
    Configure { server: String, api_key: String },
    /// Demande un NOUVEAU code d'appairage, même si l'appareil est déjà appairé (autre contrôleur, appareil retiré de la liste...).
    NewPairingCode,
    Quit,
}

#[derive(Serialize, Clone, Default, PartialEq, Debug)]
pub struct ConsentInfo {
    pub session_id: String,
    pub permissions: Vec<String>,
    pub since_ms: u64,
}

#[derive(Serialize, Clone, Default, PartialEq, Debug)]
pub struct SessionInfo {
    pub session_id: String,
    pub permissions: Vec<String>,
    pub since_ms: u64,
    /// Etat du lien WebRTC : connecting, connected, disconnected, failed, closed.
    pub state: String,
}

/// Ce que la fenêtre affiche. `link` : setup | connecting | unpaired | online | error.
#[derive(Serialize, Clone, Default, Debug)]
pub struct UiState {
    /// Version de l'application qui héberge l'hôte (renseignée par elle).
    pub version: String,
    pub device_name: String,
    pub device_id: String,
    pub fingerprint: String,
    pub server: String,
    pub link: String,
    pub link_detail: String,
    pub pairing_code: Option<String>,
    pub pairing_expires_ms: Option<u64>,
    pub allow_mouse: bool,
    pub allow_keyboard: bool,
    pub consent: Option<ConsentInfo>,
    pub session: Option<SessionInfo>,
    pub events: Vec<(u64, String)>,
}

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

pub struct UiShared {
    state: Mutex<UiState>,
    commands: UnboundedSender<UiCommand>,
    last_visible: Mutex<Option<Instant>>,
}

pub type Ui = Arc<UiShared>;

impl UiShared {
    pub fn new(commands: UnboundedSender<UiCommand>, initial: UiState) -> Ui {
        Arc::new(Self { state: Mutex::new(initial), commands, last_visible: Mutex::new(None) })
    }

    /// Modifie l'état affiché (le verrou est tenu le temps de la closure : pas d'await dedans).
    pub fn update(&self, change: impl FnOnce(&mut UiState)) {
        if let Ok(mut state) = self.state.lock() {
            change(&mut state);
        }
    }

    pub fn log(&self, line: impl Into<String>) {
        let line = line.into();
        self.update(|state| {
            state.events.push((now_ms(), line));
            if state.events.len() > MAX_EVENTS {
                state.events.remove(0);
            }
        });
    }

    pub fn snapshot(&self) -> UiState {
        self.state.lock().map(|s| s.clone()).unwrap_or_default()
    }

    /// La fenêtre signale qu'elle est ouverte et visible.
    pub fn mark_visible(&self) {
        if let Ok(mut seen) = self.last_visible.lock() {
            *seen = Some(Instant::now());
        }
    }

    /// La fenêtre est-elle ouverte ET visible ? Si oui, c'est elle qui demande l'accord ; sinon l'accord passe par une fenêtre système.
    pub fn window_visible(&self) -> bool {
        self.last_visible.lock().ok().and_then(|seen| *seen).is_some_and(|seen| seen.elapsed() < VISIBLE_WITHIN)
    }

    /// Envoie un ordre à l'hôte ; faux si l'hôte ne l'écoute plus.
    pub fn send(&self, command: UiCommand) -> bool {
        self.commands.send(command).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::mpsc;

    #[test]
    fn the_event_log_keeps_only_the_latest_lines_and_visibility_expires() {
        let (tx, _rx) = mpsc::unbounded_channel();
        let ui = UiShared::new(tx, UiState::default());
        for i in 0..20 {
            ui.log(format!("ligne {i}"));
        }
        let events = ui.snapshot().events;
        assert_eq!((events.len(), events.last().unwrap().1.as_str()), (MAX_EVENTS, "ligne 19"));
        assert!(!ui.window_visible());
        ui.mark_visible();
        assert!(ui.window_visible());
        *ui.last_visible.lock().unwrap() = Some(Instant::now() - Duration::from_secs(10));
        assert!(!ui.window_visible());
    }
}
