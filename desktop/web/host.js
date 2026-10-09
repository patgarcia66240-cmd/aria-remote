// Onglet « Cet appareil » : ce PC accepte d'être contrôlé. Ici, seulement la logique d'affichage de l'état de l'hôte (sans DOM, testée dans
// tests/host.test.mjs) ; le branchement sur la page est dans host-ui.js. L'état vient de l'hôte intégré (src/host.rs, `UiState` de host-core).

export const PERMISSION_LABEL = { view_screen: 'Voir l\'écran', control_mouse: 'Souris', control_keyboard: 'Clavier et presse-papiers' }
export const CONSENT_SECONDS = 60      // sans réponse, l'hôte refuse (agent.rs : CONSENT_TIMEOUT)
export const POLL_MS = 700             // même rythme que la fenêtre de l'agent seul
export const SESSION_TEXT = {
  connecting: 'Connexion en cours…',
  connected: 'Le contrôleur voit cet écran.',
  disconnected: 'Lien interrompu, reconnexion possible…',
  failed: 'Lien perdu.',
  closed: 'Session terminée.',
}
const LINK = { connecting: ['warn', 'Connexion…'], unpaired: ['warn', 'À appairer'], online: ['ok', 'Disponible'], error: ['bad', 'Hors ligne'], setup: ['warn', 'À configurer'] }

/** Pastille de l'en-tête : [ton, texte] ; null si l'hôte est désactivé (rien à montrer). */
export function hostBadge(state) {
  if (!state) return null
  if (state.session) return ['bad', 'Contrôlé']
  const [tone, text] = LINK[state.link] || ['warn', '…']
  return [tone, state.link === 'unpaired' && state.pairing_code ? `Code ${spaced(state.pairing_code)}` : text]
}

export const spaced = (code) => `${code.slice(0, 3)} ${code.slice(3)}`.trim()

/** Autorisations demandées, prêtes à afficher ; tout ce qui n'est pas la simple vue est « dangereux » (couleur d'alerte). */
export function permissionChips(permissions = []) {
  return permissions.map((id) => ({ id, label: PERMISSION_LABEL[id] || id, danger: id !== 'view_screen' }))
}

export const secondsLeft = (untilMs, nowMs) => Math.max(0, Math.round((untilMs - nowMs) / 1000))
export const consentSecondsLeft = (sinceMs, nowMs) => Math.max(0, CONSENT_SECONDS - Math.round((nowMs - sinceMs) / 1000))

export function codeTimerText(left) {
  return left > 0 ? `Valable encore ${Math.floor(left / 60)} min ${String(left % 60).padStart(2, '0')} s` : 'Code expiré : un nouveau va être généré.'
}

/**
 * Quelles cartes montrer selon l'état de l'hôte. Le code d'appairage demandé à la main (appareil déjà en ligne) ne s'affiche que tant qu'il est valable.
 */
export function hostView(state, now) {
  const link = state.link
  const needSetup = link === 'setup'
  const codeLive = !!state.pairing_code && !!state.pairing_expires_ms && state.pairing_expires_ms > now
  return {
    setup: needSetup,
    pairing: !needSetup && !!state.pairing_code && (link === 'unpaired' || link === 'connecting' || (link === 'online' && codeLive)),
    ready: !needSetup && link === 'online' && !state.session,
    session: !needSetup && !!state.session,
    permissions: !needSetup,
    problem: !needSetup && link === 'error',
    newCodeButton: !codeLive,
  }
}

export const sessionText = (session, clock) => `Depuis ${clock(session.since_ms)} — ${SESSION_TEXT[session.state] || session.state}`
