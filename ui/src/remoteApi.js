import { apiErrorMessage } from '../apiRuntime'
import { openSession as openSharedSession } from '../../desktop/web/session.js'

// Onglet « Maintenance à distance » d'ARIA : transport HTTP vers le backend (backend/plugins/remote). La négociation WebRTC, les entrées et
// les canaux sont ceux de l'application de bureau (desktop/web/session.js), partagés tels quels.
export * from '../../desktop/web/session.js'

const BASE = '/api/remote'

export async function api(path, options) {
  const response = await fetch(`${BASE}${path}`, options)
  const data = await response.json().catch(() => ({}))
  if (!response.ok) throw new Error(apiErrorMessage(data.detail, `Erreur HTTP ${response.status}`))
  return data
}

export const post = (path, body) => api(path, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body ?? {}) })

/** Même signature que la version commune ; `request` vaut ici le backend d'ARIA. */
export const openSession = (options) => openSharedSession({ request: { api, post }, ...options })
