// Pilote l'app installée sur Windows et photographie l'écran entier. Données inventées.
import p from 'puppeteer-core'
import { execFileSync } from 'node:child_process'
const wait = (ms) => new Promise((r) => setTimeout(r, ms))
const screen = async (name) => {
  await wait(1300)
  execFileSync('powershell', ['-NoProfile', '-Command', `Add-Type -AssemblyName System.Windows.Forms,System.Drawing; $b=[System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $i=New-Object Drawing.Bitmap $b.Width,$b.Height; [Drawing.Graphics]::FromImage($i).CopyFromScreen($b.Location,[Drawing.Point]::Empty,$b.Size); $i.Save("$PWD\\essai\\${name}.png")`])
}
if (process.argv[2] === 'ouverture') { await screen('0-ouverture'); process.exit(0) }
let b
for (let i = 0; !b; i++) {
  try { b = await p.connect({ browserURL: 'http://127.0.0.1:9222', defaultViewport: null }) } catch (e) { if (i > 20) throw e; await wait(2000) }
}
let g
while (!(g = (await b.pages())[0])) await wait(500)
await g.waitForFunction(() => window.__TAURI_INTERNALS__ && document.querySelector('button'), { timeout: 30000 })
const errors = []
g.on('pageerror', (e) => errors.push(e.message))
const call = (cmd, args = {}) => g.evaluate((cmd, args) => window.__TAURI_INTERNALS__.invoke('call', { cmd, args }), cmd, args)
const click = async (t) => {
  const ok = await g.evaluate((t) => { const x = [...document.querySelectorAll('button')].filter((x) => x.offsetParent && x.innerText.trim().startsWith(t)).at(-1); x?.click(); return !!x }, t)
  if (!ok) throw Error('Bouton absent : ' + t)
  await wait(600)
}
const pin = async (s) => { for (const c of s) await g.keyboard.press(c); await wait(1200) }

await screen('1-demarrage')
await click('Passer'); await click('Créer un espace')
await g.keyboard.type('Marie Exemple'); await g.keyboard.press('Enter'); await wait(700)
await pin('271828'); await pin('271828')
const noms = ['MOUKOKO', 'NGOMA', 'OKEMBA', 'MABIALA', 'ITOUA', 'SAMBA'], pre = ['Grâce', 'Prosper', 'Aline', 'Hervé', 'Reine']
const csv = 'Numéro CAMU;Nom;Prénom\n' + Array.from({ length: 40 }, (_, i) => `${9000000 + i};${noms[i % 6]};${pre[i % 5]}`).join('\n')
const lot = await call('import_preview', { name: 'Société Exemple A.csv', b64: Buffer.from(csv).toString('base64') })
await call('import_confirm', { co: lot.co, dups: [] })
await call('stock_receive', { qty: 500, date: '2026-12-20', motif: 'Exemple', obs: '' })
await call('stock_grant', { qty: 200, date: '2026-12-20', obs: '' })
const { rows } = await call('records', { view: 'base', limit: 40, offset: 0, q: '', scope: '', st: [], co: '' })
for (let k = 0; k < 5; k++) await call('produce', { ids: rows.slice(k * 5, k * 5 + 2 + (k % 4)).map((r) => r.id), date: `2026-12-${26 + k}` })
await click('Production'); await screen('2-production')
await click('Tableau de bord'); await screen('3-tableau-de-bord')
await click('Réglages'); await screen('4-reglages')
const st = await call('stock')
if (st.sru.now >= 200) throw Error('Le stock ne baisse pas')
// Seulement au lancement manuel : cela crée un espace de test sur le serveur.
if (process.env.ESSAI_SYNC) {
  const s = await call('sync_enable')
  await call('sync_now')
  console.log('Synchronisation depuis Windows :', s.sync.on && !s.sync.error)
}
await g.reload(); await wait(1500); await screen('5-code-pin')
console.log('Erreurs de page :', errors)
await b.disconnect()
if (errors.length) process.exit(1)
