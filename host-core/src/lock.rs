//! Verrou d'instance : un seul hôte par appareil. Un fichier ouvert en exclusivité tant que l'hôte tourne (relâché à l'arrêt, ou si le processus meurt).
//! Évite deux hôtes (l'agent seul et l'application de bureau) sur la même identité, qui se voleraient la connexion au serveur.
//! Sous Windows le partage du fichier est refusé aux autres processus ; ailleurs le verrou ne protège pas (les hôtes y servent au développement).
use std::fs::{File, OpenOptions};
use std::path::Path;

pub struct InstanceLock(#[allow(dead_code)] File);

impl InstanceLock {
    /// Prend le verrou associé au fichier de configuration de l'appareil ; échoue si un autre hôte le tient.
    pub fn take(config_path: &Path) -> Result<InstanceLock, String> {
        let mut options = OpenOptions::new();
        options.write(true).create(true).truncate(false);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            options.share_mode(0);
        }
        if let Some(parent) = config_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        options
            .open(config_path.with_extension("lock"))
            .map(InstanceLock)
            .map_err(|_| "Un autre hôte ARIA Remote (l'agent ou l'application de bureau) utilise déjà cet appareil : ferme-le d'abord.".to_string())
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn the_lock_is_exclusive_while_held() {
        let dir = std::env::temp_dir().join(format!("aria-host-lock-{}", std::process::id()));
        let config = dir.join("config.json");
        let first = InstanceLock::take(&config).expect("premier verrou");
        assert!(InstanceLock::take(&config).is_err(), "un second hôte doit être refusé");
        drop(first);
        assert!(InstanceLock::take(&config).is_ok(), "le verrou est relâché à l'arrêt");
        std::fs::remove_dir_all(dir).ok();
    }
}
