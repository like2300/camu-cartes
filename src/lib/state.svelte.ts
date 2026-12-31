import { call, native, type Status } from './api'

export type Page = 'db' | 'base' | 'prod' | 'rej' | 'dup' | 'trans' | 'stock' | 'hist' | 'set' | 'more'
export const PAGES: { id: Page; name: string; short?: string; icon: string }[] = [
  { id: 'db', name: 'Tableau de bord', short: 'Accueil', icon: 'home' },
  { id: 'base', name: 'Assurés', icon: 'people' },
  { id: 'prod', name: 'Production', icon: 'card' },
  { id: 'trans', name: 'Transmission', short: 'Envois', icon: 'send' },
  { id: 'rej', name: 'Rejets', icon: 'reject' },
  { id: 'dup', name: 'Doublons', icon: 'copy' },
  { id: 'stock', name: 'Stock de cartes', icon: 'box' },
  { id: 'hist', name: 'Historique', icon: 'clock' },
]

export interface Update { version: string; notes: string }

const mq = window.matchMedia('(max-width: 760px)')

export const app = $state({
  st: null as Status | null,
  page: 'db' as Page,
  small: mq.matches,
  /** Augmente à chaque changement de données : les pages se rechargent. */
  rev: 0,
  toasts: [] as { id: number; text: string; bad: boolean }[],
  info: { version: '1.0.0', mobile: false },
  update: null as Update | null,
  importing: false,
})
mq.addEventListener('change', (e) => (app.small = e.matches))

let n = 0
export function toast(text: unknown, bad = false) {
  const id = ++n
  app.toasts.push({ id, text: String(text), bad })
  setTimeout(() => (app.toasts = app.toasts.filter((t) => t.id !== id)), bad ? 6000 : 3200)
}

export async function refresh() {
  app.st = await call<Status>('status')
  app.rev++
}

let timer: ReturnType<typeof setTimeout> | undefined
/** Envoie les changements peu après la dernière action. */
function soon() {
  if (!app.st?.sync.on) return
  clearTimeout(timer)
  timer = setTimeout(syncNow, 1500)
}
export async function syncNow() {
  if (!app.st?.sync.on) return
  try { await call('sync_now') } catch { /* le message est dans status.sync.error */ }
  await refresh()
}

/** Action qui change des données : message, rechargement, envoi. */
export async function act<T = any>(cmd: string, args: Record<string, unknown>, done?: string | ((r: T) => string)): Promise<T | undefined> {
  try {
    const r = await call<T>(cmd, args)
    if (done) toast(typeof done === 'string' ? done : done(r))
    await refresh()
    soon()
    return r
  } catch (e) {
    toast(e, true)
  }
}

export const can = (p: string) => !!app.st?.me && (p === 'set' || p === 'more' || app.st.me.perms.includes(p))
export const admin = () => app.st?.me?.role === 'admin'
export function go(p: Page) { app.page = p; document.querySelector('main')?.scrollTo(0, 0) }
export function firstPage(): Page { return PAGES.find((p) => can(p.id))?.id ?? 'set' }

export async function lock() {
  app.st = await call<Status>('logout')
}

/** Panneaux ouverts, pour le bouton retour d'Android. */
export const layers: (() => void)[] = []
export async function back() {
  const top = layers.at(-1)
  if (top) return top()
  if (app.st?.me && app.page !== firstPage()) return go(firstPage())
  if (native) (await import('@tauri-apps/api/core')).invoke('leave')
}
