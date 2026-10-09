# Plan : une seule application ARIA Remote (contrôler + être contrôlé)

## Objectif
Aujourd'hui : `agent/` (hôte, UI HTML servie par axum), `desktop/` (contrôleur Tauri) et `ui/` (contrôleur dans ARIA) sont trois surfaces, dont deux
copies de la logique de session. Cible : **une application** avec deux onglets, **Contrôler** et **Cet appareil**, et un réglage
« Autoriser la prise de contrôle de ce PC » (désactivé = PC contrôleur pur). L'exe `remote-agent` seul reste pour les PC sans fenêtre.

## Invariants à ne jamais casser
- L'hôte n'est jamais caché : fenêtre ou icône de notification visible tant que l'hôte est actif ; consentement demandé pour CHAQUE session.
- La clé du contrôleur et la clé privée de l'appareil restent côté Rust, jamais envoyées à la fenêtre.
- Un agent ancien et un contrôleur récent (et inversement) continuent de fonctionner (message `info` > `features`).

## Étapes (chacune livrable et testable seule)

### 1. Session JS partagée (aucun changement visible) — FAIT
Réalisé autrement que prévu : pas de `shared/` (Tauri ne sert que `desktop/web/`). La version unique vit dans `desktop/web/session.js` et `tools.js` ; `ui/src/remoteApi.js` et `remoteTools.js` les ré-exportent (transport HTTP en plus). Hôte ARIA : `frontend/remoteIntegration.js` expose `remoteSharedRoot` pour `server.fs.allow`. `machines.js` n'est pas fusionné : le rendu diffère (chaînes SVG contre JSX).
- Créer `shared/session.js` à partir de `desktop/web/session.js` et de la partie session de `ui/src/remoteApi.js` (constantes, `FrameAssembler`,
  `pointerMessage`, `wheelMessage`, `keyMessage`, `openSession`). Seul le transport diffère : `desktop` passe par `invoke`, `ui` par `fetch` →
  `openSession` reçoit une fonction `request(method, path, body)` injectée (déjà le cas pour `createRequest(invoke)`).
- Même traitement pour `desktop/web/tools.js` et `ui/src/remoteTools.js`, `machines.js` et `remoteMachines.jsx` (logique, pas le rendu).
- `ui/` et `desktop/` importent `shared/` (alias Vite côté ARIA, chemin relatif côté Tauri : à vérifier avec `frontendDist`).
- Tests : déplacer `session.test.mjs`/`tools.test.mjs` dans `shared/tests`, garder `remoteApi.test.js` et `RemoteControl.test.jsx` verts.
- Risque : le dépôt `aria-remote` est un sous-module de `pc-assistant`. `shared/` doit être dans ce dépôt, pas dans `frontend/`.

### 2. Crate Rust de l'hôte — FAIT
Réalisé sans workspace Cargo : `host-core/` est une dépendance par chemin de `agent/` (chacun garde son `Cargo.lock` et son `target/`, donc le CI de l'agent change à peine : `paths` et `workspaces` étendus, tests de `host-core` ajoutés). `ui.rs` est scindé : état/ordres (`UiShared`, `UiCommand`, `UiState`) dans `host-core`, serveur local + ouverture de fenêtre (`WebUi`) dans `agent`. `minimize_window` va dans `host-core::window`, `default_input` dans `host-core::input`. `UiState.version` est renseigné par l'application hôte. Tests : 62 (`host-core`) + 5 (`agent`). Le desktop utilisera la même dépendance par chemin à l'étape 3. Texte d'origine :
- Workspace Cargo à la racine (`agent`, `desktop`, nouvelle `host-core`).
- `host-core` reprend de `agent/src` : `agent.rs`, `session.rs`, `pipeline.rs`, `capture/`, `input/`, `clipboard.rs`, `identity.rs`, `config.rs`,
  `network/`, `platform.rs`. Il expose un `Host::start(config, ui_sink)`.
- Le point d'entrée existe déjà : `ui.rs` définit `UiState` (état affiché) et `UiCommand` (consentement, arrêt, permissions, réglage serveur, nouveau code,
  quitter) autour d'un canal. `host-core` garde ce couple ; seul le serveur axum et `open_window` restent dans `agent`.
- `agent` devient un binaire mince : clap + axum/`ui.rs` + `host-core`. Comportement identique, tests existants inchangés.
- Dépendances : `webrtc`, `xcap`, `enigo`, `rfd` entrent dans le build Tauri. Mesurer la taille de l'exe (le desktop est en `opt-level = "z"` + LTO ; le
  commentaire de `agent/Cargo.toml` signale un LTO très lent avec `webrtc` : garder le profil de l'agent pour l'exe unifié, ou comparer).
- Risque : `rfd` (fenêtre de consentement native) et la fenêtre Tauri. Le consentement doit apparaître même si la fenêtre est réduite ou masquée.

### 3. Onglet « Cet appareil » dans le desktop
- `desktop/src` : commandes Tauri `host_state`, `host_consent`, `host_stop`, `host_allow`, `host_new_code`, qui appellent `Host` en process.
  État poussé par événement Tauri (pas de sondage).
- `desktop/web` : barre d'onglets (Contrôler | Cet appareil), contenu de `agent/ui/index.html` repris en composants (code, permissions, session entrante,
  journal, modale de consentement). La modale de consentement vit au niveau de l'application, pas dans un onglet.
- Pastille d'état dans l'en-tête, visible partout : « Disponible · 483 921 », « Contrôlé par … », « Hôte désactivé ».
- Réglage `host_enabled` dans `desktop/src/config.rs` ; désactivé = `Host` jamais démarré (pas de WSS, pas d'onglet). Activer/désactiver sans redémarrer.
- Fermer la fenêtre avec l'hôte actif : réduire dans la zone de notification (icône Tauri) au lieu de quitter ; « Quitter » arrête vraiment l'hôte.
- Autorisations Tauri (`capabilities/`) : rien de plus pour la fenêtre ; les commandes hôte n'exposent ni clé ni chemin.

### 4. Cas limites
- Le PC se contrôle lui-même (même `device_id` dans la liste) : masquer l'appareil local dans « Contrôler » ou le marquer « Ce PC » et désactiver Se connecter.
- Session sortante et session entrante simultanées : la réduction automatique de la fenêtre (agent 1.9.0) ne doit viser que la fenêtre de l'hôte, pas celle du
  contrôleur. Prévoir deux fenêtres Tauri (principale, session) ou un état explicite.
- Deux instances (agent seul + desktop sur le même PC) : verrou d'instance sur le fichier de config de l'appareil ; la seconde affiche un message clair.
- Migration : le desktop lit l'identité existante de l'agent (`config::default_path`) pour garder le même appareil appairé.

### 5. Livraison
- Version du desktop 0.5.0 (hôte intégré), l'agent reste sur sa version propre. Mettre à jour `build-desktop.yml` (cibles Windows, dépendances de `webrtc`)
  et la page `download/` (une seule application recommandée, l'agent seul en « avancé »).
- Docs : `README.md` (tableau des dossiers), `desktop/README.md`, `REMOTE_ARCHITECTURE.md`. Mettre `PLAN_UNIFICATION.md` à « fait » au fur et à mesure.

## Ordre et estimation
1 (petit, sûr) → 2 (le plus gros, refactoring sans nouveauté) → 3 (UI) → 4 → 5. Le gain visible arrive à l'étape 3 ; les étapes 1 et 2 réduisent la dette
et se livrent seules.

## Décisions à prendre avant l'étape 3
- Valeur par défaut de `host_enabled` : activé ou désactivé à la première installation ?
- Garde-t-on l'onglet « Maintenance à distance » dans ARIA tel quel (contrôleur seul) ? Recommandé : oui, il partage `shared/` après l'étape 1.
