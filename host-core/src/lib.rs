//! Cœur de l'hôte ARIA Remote (docs/REMOTE_ARCHITECTURE.md) : capture de l'écran, souris, clavier, WebRTC, appairage et consentement.
//! Partagé par l'agent (`agent/`, fenêtre = page web locale) et, à terme, par l'application de bureau. L'application hôte fournit la fenêtre :
//! elle publie/lit l'état par `ui::UiShared` et envoie les ordres de la personne (consentement, arrêt, permissions) sur le canal `ui::UiCommand`.

pub mod agent;
pub mod capture;
pub mod clipboard;
pub mod config;
pub mod identity;
pub mod input;
pub mod lock;
pub mod network;
pub mod pipeline;
pub mod platform;
pub mod session;
pub mod ui;
pub mod window;
