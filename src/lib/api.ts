import { invoke } from '@tauri-apps/api/core'

export const native = '__TAURI_INTERNALS__' in window

/** Appelle le moteur Rust. Rejette avec un message français prêt à afficher. */
export async function call<T = any>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  if (native) return invoke<T>('call', { cmd, args })
  const r = await fetch('/api/' + cmd, { method: 'POST', body: JSON.stringify(args) })
  if (!r.ok) throw await r.text()
  return r.json()
}

export interface Out { name: string; b64: string }

/** Enregistre un fichier créé par le moteur. Renvoie faux si la personne annule. */
export async function save(f: Out): Promise<boolean> {
  if (native) return invoke<boolean>('save_file', { name: f.name, b64: f.b64 })
  const a = document.createElement('a')
  a.href = 'data:application/octet-stream;base64,' + f.b64
  a.download = f.name
  a.click()
  return true
}

/** Ouvre le sélecteur de fichiers du système. */
export function pick(accept: string): Promise<Out | null> {
  return new Promise((done, fail) => {
    const i = document.createElement('input')
    i.type = 'file'
    i.accept = accept
    i.oncancel = () => done(null)
    i.onchange = () => {
      const f = i.files?.[0]
      if (!f) return done(null)
      const r = new FileReader()
      r.onerror = () => fail('Fichier illisible.')
      r.onload = () => done({ name: f.name, b64: String(r.result).split(',')[1] ?? '' })
      r.readAsDataURL(f)
    }
    i.click()
  })
}
export const SHEETS = '.xlsx,.xls,.csv,application/vnd.openxmlformats-officedocument.spreadsheetml.sheet,application/vnd.ms-excel,text/csv,text/comma-separated-values'

export interface Rec {
  id: string; co: string; nc: string; nom: string; prenom: string; st: string
  di?: string; dp?: string; dt?: string; recip?: string; motif?: string; action?: string; obs?: string
  date_rejet?: string; date_reimp?: string; dup_source?: string; dup_motif?: string; dup_obs?: string; dup_decision?: string
  was_rejected?: boolean; was_doublon?: boolean
}
export interface Me { id: string; name: string; role: string; perms: string[] }
export interface Status {
  ready: boolean
  users: { id: string; name: string; role: string }[]
  me: Me | null
  sync: { on: boolean; pending: number; at: number | null; error: string | null; busy: boolean }
  badges: Record<string, number> | null
}

export const ST: Record<string, [string, string]> = {
  en_attente: ['En attente', 'amber'], produit: ['Produit', 'green'], rejete: ['Rejeté', 'red'],
  en_reimp: ['Réimp. en cours', 'amber'], reimprimi: ['Réimprimé', 'green'], doublon: ['Doublon', 'violet'], transmis: ['Transmis', 'blue'],
}
const p2 = (n: number) => String(n).padStart(2, '0')
export const today = () => { const d = new Date(); return `${d.getFullYear()}-${p2(d.getMonth() + 1)}-${p2(d.getDate())}` }
export const fd = (d?: string | null) => (d ? d.slice(0, 10).split('-').reverse().join('/') : '—')
export const nn = (n: number) => Math.round(n).toLocaleString('fr-FR')
export const plural = (n: number, one: string, many = one + 's') => `${nn(n)} ${n > 1 ? many : one}`
