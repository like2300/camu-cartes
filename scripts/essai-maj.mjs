import p from 'puppeteer-core'
const wait = (ms) => new Promise((r) => setTimeout(r, ms))
let b
for (let i = 0; !b; i++) {
  try { b = await p.connect({ browserURL: 'http://127.0.0.1:9222', defaultViewport: null }) } catch (e) { if (i > 20) throw e; await wait(2000) }
}
let g
while (!(g = (await b.pages())[0])) await wait(500)
await g.waitForFunction(() => window.__TAURI_INTERNALS__ && document.querySelector('button'), { timeout: 30000 })
const run = (cmd) => g.evaluate((cmd) => window.__TAURI_INTERNALS__.invoke(cmd), cmd)
console.log('Version de départ :', (await run('info')).version)
const u = await run('update_check')
console.log('Mise à jour trouvée :', u)
if (!u) process.exit(1)
// L'app se ferme pendant l'installation : la fin de connexion est normale.
const r = await Promise.race([run('update_install').then(() => 'ok', (e) => String(e.message ?? e)), wait(60000)])
console.log('Installation :', r)
if (/impossible|signature/i.test(r ?? '')) process.exit(1)
process.exit(0)
