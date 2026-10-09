// Onglet « Cet appareil » : branche l'état de l'hôte intégré (host.js) sur la page. Tout passe par les commandes Rust `host_*` : la page ne
// touche jamais au réseau ni à l'écran de ce PC, elle affiche l'état et transmet les ordres de la personne (consentement, arrêt, permissions).
import { POLL_MS, codeTimerText, consentSecondsLeft, hostBadge, hostView, permissionChips, secondsLeft, sessionText } from './host.js'

const clock = (ms) => new Date(ms).toLocaleTimeString('fr-FR')
const message = (error) => (typeof error === 'string' ? error : error?.message || 'Erreur inattendue.')

/**
 * `getServer()` : adresse du serveur du contrôleur, proposée par défaut pour déclarer ce PC.
 */
export function createHost({ $, invoke, getServer }) {
  let enabled = false
  let state = null
  let pollTimer = null
  let editingSetup = false
  let allowTouched = 0
  let controlling = false      // cette fenêtre contrôle un autre PC (l'en-tête est alors occupé)
  const show = (el, on) => { el.hidden = !on }
  const showError = (text) => { $('h-err').textContent = text || ''; show($('h-err'), !!text) }
  const order = (command, args = {}) => invoke(command, args).then(() => poll()).catch((error) => showError(message(error)))

  async function poll() {
    if (!enabled) return
    try {
      state = await invoke('host_state', { visible: document.visibilityState === 'visible' })
    } catch {
      state = null
    }
    render()
  }

  function startPolling() { if (!pollTimer) { pollTimer = setInterval(poll, POLL_MS); poll() } }
  function stopPolling() { clearInterval(pollTimer); pollTimer = null }

  async function setEnabled(on) {
    $('h-enabled').disabled = true
    try {
      await invoke('host_set_enabled', { enabled: on })
      enabled = on
      showError('')
    } catch (error) {
      showError(message(error))
    } finally {
      $('h-enabled').disabled = false
    }
    if (enabled) startPolling(); else { stopPolling(); state = null }
    render()
  }

  function renderPill() {
    const badge = hostBadge(state)
    // Pendant un contrôle sortant l'en-tête est occupé : la pastille n'y reste que si quelqu'un nous contrôle.
    const visible = !!badge && (!controlling || !!state?.session)
    show($('host-pill'), visible)
    if (visible) { $('host-pill').className = `pill ${badge[0]}`; $('host-pill-text').textContent = badge[1] }
  }

  function renderConsent(now) {
    const consent = state?.consent
    $('h-consent').classList.toggle('on', !!consent)
    if (!consent) return
    $('h-consent-chips').replaceChildren(...chips(consent.permissions))
    $('h-consent-timer').textContent = `Sans réponse dans ${consentSecondsLeft(consent.since_ms, now)} s, la demande est refusée.`
    $('h-accept').dataset.id = $('h-refuse').dataset.id = consent.session_id
  }

  function chips(permissions) {
    return permissionChips(permissions).map((chip) => {
      const node = document.createElement('span')
      node.className = 'chip' + (chip.danger ? ' danger' : '')
      node.textContent = chip.label
      return node
    })
  }

  function render() {
    const now = Date.now()
    if ($('h-enabled').checked !== enabled) $('h-enabled').checked = enabled
    show($('h-off'), !enabled)
    show($('h-on'), enabled)
    renderPill()
    renderConsent(now)
    if (!enabled || !state) return
    const view = hostView(state, now)
    show($('h-setup'), view.setup || editingSetup)
    if (view.setup && !$('h-srv').dataset.touched && !$('h-srv').value) $('h-srv').value = getServer() || ''
    show($('h-pair'), view.pairing)
    show($('h-ready'), view.ready)
    show($('h-session'), view.session)
    show($('h-perms'), view.permissions)
    show($('h-problem'), view.problem)
    show($('h-new-code-row'), view.newCodeButton)
    if (view.problem) $('h-problem-text').textContent = state.link_detail || 'Le serveur est injoignable.'
    if (state.pairing_code) {
      $('h-code').replaceChildren(...[...state.pairing_code].map((digit) => Object.assign(document.createElement('span'), { textContent: digit })))
      $('h-code-timer').textContent = state.pairing_expires_ms ? codeTimerText(secondsLeft(state.pairing_expires_ms, now)) : ''
    }
    if (state.session) {
      $('h-session-chips').replaceChildren(...chips(state.session.permissions))
      $('h-session-state').textContent = sessionText(state.session, clock)
    }
    // Ce que la personne vient de changer n'est pas écrasé par un état encore ancien.
    if (now - allowTouched > 1500) { $('h-allow-mouse').checked = state.allow_mouse; $('h-allow-keyboard').checked = state.allow_keyboard }
    $('h-events').replaceChildren(...[...state.events].reverse().map(([ms, line]) => {
      const item = document.createElement('li')
      const time = Object.assign(document.createElement('time'), { textContent: clock(ms) })
      item.append(time, line)
      return item
    }))
    $('h-name').textContent = state.device_name || ''
    $('h-fp').textContent = state.fingerprint || '—'
    $('h-server').textContent = (state.server || '—').replace(/^https?:\/\//, '')
  }

  function saveSetup() {
    editingSetup = false
    order('host_configure', { server: $('h-srv').value, apiKey: $('h-key').value })
    $('h-key').value = ''
  }

  $('h-enabled').addEventListener('change', (event) => setEnabled(event.target.checked))
  $('h-save').addEventListener('click', saveSetup)
  $('h-key').addEventListener('keydown', (event) => { if (event.key === 'Enter') saveSetup() })
  $('h-srv').addEventListener('input', () => { $('h-srv').dataset.touched = '1' })
  $('h-change-server').addEventListener('click', () => { editingSetup = true; render(); $('h-srv').focus() })
  $('h-new-code').addEventListener('click', () => order('host_new_pairing_code'))
  $('h-accept').addEventListener('click', () => order('host_consent', { sessionId: $('h-accept').dataset.id, accept: true }))
  $('h-refuse').addEventListener('click', () => order('host_consent', { sessionId: $('h-refuse').dataset.id, accept: false }))
  $('h-stop').addEventListener('click', () => order('host_stop_session'))
  const sendAllow = () => { allowTouched = Date.now(); order('host_allow', { mouse: $('h-allow-mouse').checked, keyboard: $('h-allow-keyboard').checked }) }
  $('h-allow-mouse').addEventListener('change', sendAllow)
  $('h-allow-keyboard').addEventListener('change', sendAllow)
  $('h-copy').addEventListener('click', async () => {
    const code = state?.pairing_code
    if (!code) return
    try { await navigator.clipboard.writeText(code) } catch { return }
    $('h-copy').textContent = 'Code copié ✓'
    setTimeout(() => { $('h-copy').textContent = 'Copier le code' }, 2000)
  })
  $('h-quit').addEventListener('click', () => invoke('quit_app').catch((error) => showError(message(error))))
  setInterval(render, 1000)

  return {
    /** À l'ouverture : l'hôte a-t-il été activé au lancement précédent ? */
    init(isEnabled) { enabled = isEnabled; if (enabled) startPolling(); render() },
    /** L'en-tête est occupé quand cette fenêtre contrôle un autre PC. */
    setControlling(on) { controlling = on; renderPill() },
  }
}
