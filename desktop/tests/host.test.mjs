// Tests de la logique d'affichage de l'hôte (web/host.js) : `node --test tests` depuis desktop/.
import assert from 'node:assert/strict'
import { describe, it } from 'node:test'
import { CONSENT_SECONDS, codeTimerText, consentSecondsLeft, hostBadge, hostView, permissionChips, secondsLeft, sessionText, spaced } from '../web/host.js'

const online = { link: 'online', session: null, pairing_code: null, pairing_expires_ms: null }

describe('pastille de l\'hôte', () => {
  it('ne montre rien quand l\'hôte est désactivé', () => assert.equal(hostBadge(null), null))
  it('dit « Contrôlé » pendant une session, quel que soit le lien', () => {
    assert.deepEqual(hostBadge({ ...online, session: { state: 'connected' } }), ['bad', 'Contrôlé'])
  })
  it('donne le code d\'appairage quand l\'appareil est à appairer', () => {
    assert.deepEqual(hostBadge({ link: 'unpaired', pairing_code: '483921' }), ['warn', 'Code 483 921'])
    assert.deepEqual(hostBadge({ link: 'unpaired', pairing_code: null }), ['warn', 'À appairer'])
  })
  it('traduit les autres états du lien', () => {
    assert.deepEqual(hostBadge(online), ['ok', 'Disponible'])
    assert.deepEqual(hostBadge({ link: 'error' }), ['bad', 'Hors ligne'])
    assert.deepEqual(hostBadge({ link: 'setup' }), ['warn', 'À configurer'])
    assert.deepEqual(hostBadge({ link: 'inconnu' }), ['warn', '…'])
  })
  it('espace le code en deux groupes', () => assert.equal(spaced('483921'), '483 921'))
})

describe('autorisations demandées', () => {
  it('marque dangereux tout ce qui dépasse la vue', () => {
    assert.deepEqual(permissionChips(['view_screen', 'control_mouse', 'control_keyboard']), [
      { id: 'view_screen', label: 'Voir l\'écran', danger: false },
      { id: 'control_mouse', label: 'Souris', danger: true },
      { id: 'control_keyboard', label: 'Clavier et presse-papiers', danger: true },
    ])
  })
  it('garde l\'identifiant d\'une permission inconnue, en alerte', () => {
    assert.deepEqual(permissionChips(['nouvelle']), [{ id: 'nouvelle', label: 'nouvelle', danger: true }])
    assert.deepEqual(permissionChips(), [])
  })
})

describe('minuteries', () => {
  it('compte à rebours du consentement, jamais négatif', () => {
    assert.equal(consentSecondsLeft(1000, 1000), CONSENT_SECONDS)
    assert.equal(consentSecondsLeft(1000, 31000), 30)
    assert.equal(consentSecondsLeft(1000, 500000), 0)
  })
  it('durée de validité du code', () => {
    assert.equal(secondsLeft(10000, 4000), 6)
    assert.equal(secondsLeft(10000, 20000), 0)
    assert.equal(codeTimerText(125), 'Valable encore 2 min 05 s')
    assert.equal(codeTimerText(0), 'Code expiré : un nouveau va être généré.')
  })
})

describe('cartes montrées', () => {
  const now = 100000
  const code = '123456'
  it('première utilisation : seulement la configuration', () => {
    const view = hostView({ link: 'setup', session: null }, now)
    assert.equal(view.setup, true)
    assert.deepEqual([view.pairing, view.ready, view.session, view.permissions, view.problem], [false, false, false, false, false])
  })
  it('appareil à appairer : le code et les permissions', () => {
    const view = hostView({ link: 'unpaired', pairing_code: code, pairing_expires_ms: now + 1000 }, now)
    assert.deepEqual([view.pairing, view.ready, view.permissions, view.newCodeButton], [true, false, true, false])
  })
  it('appareil en ligne : prêt, et un code demandé à la main seulement tant qu\'il est valable', () => {
    assert.equal(hostView(online, now).ready, true)
    assert.equal(hostView(online, now).newCodeButton, true)
    const asked = hostView({ ...online, pairing_code: code, pairing_expires_ms: now + 5000 }, now)
    assert.deepEqual([asked.pairing, asked.newCodeButton], [true, false])
    const expired = hostView({ ...online, pairing_code: code, pairing_expires_ms: now - 5000 }, now)
    assert.deepEqual([expired.pairing, expired.newCodeButton], [false, true])
  })
  it('session en cours : la carte de session remplace « prêt »', () => {
    const view = hostView({ ...online, session: { state: 'connected', since_ms: 0 } }, now)
    assert.deepEqual([view.session, view.ready], [true, false])
  })
  it('lien en erreur : le problème est montré', () => assert.equal(hostView({ link: 'error' }, now).problem, true))
})

it('texte de session', () => {
  assert.equal(sessionText({ since_ms: 5, state: 'connected' }, (ms) => `t${ms}`), 'Depuis t5 — Le contrôleur voit cet écran.')
  assert.equal(sessionText({ since_ms: 5, state: 'autre' }, (ms) => `t${ms}`), 'Depuis t5 — autre')
})
