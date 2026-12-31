import { native } from './api'
import { app, back, lock, refresh, syncNow, toast } from './state.svelte'

// --- apparence ---
export const theme = $state({ pick: localStorage.getItem('theme') ?? 'auto' })
const dark = window.matchMedia('(prefers-color-scheme: dark)')
function paint() {
  document.documentElement.dataset.theme = theme.pick === 'auto' ? (dark.matches ? 'dark' : 'light') : theme.pick
}
export function setTheme(v: string) { theme.pick = v; localStorage.setItem('theme', v); paint() }
dark.addEventListener('change', paint)
paint()

// --- verrouillage automatique ---
export const delay = $state({ min: +(localStorage.getItem('delay') ?? 5) })
export function setDelay(m: number) { delay.min = m; localStorage.setItem('delay', String(m)) }
let seen = Date.now()
const idle = () => { if (app.st?.me && Date.now() - seen > delay.min * 60_000) lock() }
for (const e of ['pointerdown', 'keydown', 'wheel', 'touchmove']) window.addEventListener(e, () => (seen = Date.now()), { passive: true })
setInterval(idle, 10_000)
document.addEventListener('visibilitychange', () => {
  if (document.hidden) return
  idle()
  if (app.st?.me) syncNow()
})

// --- mises à jour ---
export const upd = $state({ done: 0, total: 0, busy: false })
export async function checkUpdate(loud = false) {
  if (!native) { if (loud) toast("Les mises à jour marchent dans l'application installée."); return }
  const { invoke } = await import('@tauri-apps/api/core')
  try {
    app.update = await invoke('update_check')
    if (loud && !app.update) toast('Vous avez la dernière version')
  } catch (e) { if (loud) toast(e, true) }
}
export async function installUpdate() {
  const { invoke } = await import('@tauri-apps/api/core')
  upd.busy = true
  upd.done = 0
  try {
    await invoke('update_install')
    if (app.info.mobile) toast("Confirmez l'installation sur l'écran d'Android")
  } catch (e) { toast(e, true) }
  upd.busy = false
}

export async function boot() {
  if (native) {
    const { invoke } = await import('@tauri-apps/api/core')
    const { listen } = await import('@tauri-apps/api/event')
    app.info = await invoke('info')
    listen('synced', refresh)
    listen<[number, number]>('update-progress', (e) => { [upd.done, upd.total] = e.payload })
    if (app.info.mobile) (await import('@tauri-apps/api/app')).onBackButtonPress(back).catch(() => {})
    setTimeout(checkUpdate, 4000)
    setInterval(checkUpdate, 6 * 3600_000)
  }
  await refresh()
}
