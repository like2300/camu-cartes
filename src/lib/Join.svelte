<script lang="ts">
  import { call, native } from './api'
  import { app, refresh, toast, layers } from './state.svelte'
  import Icon from './Icon.svelte'
  let { ondone }: { ondone?: () => void } = $props()
  let code = $state(''), error = $state(''), busy = $state(false), scanning = $state(false)
  const show = (v: string) => { const c = v.toUpperCase().replace(/[^A-Z0-9]/g, '').slice(0, 10); return c.length > 5 ? c.slice(0, 5) + '-' + c.slice(5) : c }

  async function join(c: string) {
    busy = true; error = ''
    try { await call('pair_join', { code: c }); await refresh(); toast('Appareil connecté'); ondone?.() } catch (e) { error = String(e) }
    busy = false
  }
  async function stop() {
    const s = await import('@tauri-apps/plugin-barcode-scanner')
    await s.cancel().catch(() => {})
    end()
  }
  async function scan() {
    error = ''
    const s = await import('@tauri-apps/plugin-barcode-scanner')
    try {
      let p = await s.checkPermissions()
      if (p !== 'granted') p = await s.requestPermissions()
      if (p !== 'granted') { error = "L'appareil photo est bloqué. Autorisez-le dans les réglages du téléphone, ou tapez le code."; return }
      scanning = true
      layers.push(stop)
      document.documentElement.classList.add('scan')
      const r = await s.scan({ windowed: true, formats: [s.Format.QRCode] })
      end()
      if (r.content.startsWith('camu-cartes:')) await join(r.content)
      else error = 'Ce QR code ne vient pas de CAMU Cartes.'
    } catch { end() }
  }
  function end() {
    scanning = false
    const i = layers.indexOf(stop)
    if (i >= 0) layers.splice(i, 1)
    document.documentElement.classList.remove('scan')
  }
  // Le cadre de visée reste visible quand le reste de l'app est masqué.
  const body = (n: HTMLElement) => { document.body.append(n); return { destroy: () => n.remove() } }
</script>

<div class="join">
  <h1>Rejoindre un espace</h1>
  <p class="sub">Sur l'autre appareil, ouvrez Réglages, Synchronisation, puis « Connecter un appareil ».</p>
  {#if native && app.info.mobile}
    <button class="btn pri" onclick={scan} disabled={busy}><Icon name="qr" />Scanner le QR code</button>
    <span class="sub">ou tapez le code</span>
  {/if}
  <form onsubmit={(e) => { e.preventDefault(); join(code) }}>
    <input class="in" value={code} oninput={(e) => { code = show(e.currentTarget.value); e.currentTarget.value = code }} placeholder="XXXXX-XXXXX" aria-label="Code" autocapitalize="characters" autocomplete="off" spellcheck="false" />
    <button class="btn" class:pri={!app.info.mobile} disabled={code.length < 11 || busy}>{busy ? 'Connexion…' : 'Se connecter'}</button>
  </form>
  {#if error}<p class="err" role="alert">{error}</p>{/if}
</div>

{#if scanning}
  <div class="view" use:body>
    <p>Placez le QR code dans le cadre</p><i></i>
    <button class="btn" onclick={stop}>Annuler</button>
  </div>
{/if}

<style>
  .join { display: grid; gap: 12px; justify-items: center; text-align: center; width: 100% }
  h1 { font-size: 24px }
  .join > .btn, form { width: 100% }
  form { display: grid; gap: 12px }
  .in { text-align: center; font-size: 22px; letter-spacing: .12em; min-height: 54px; font-family: ui-monospace, Consolas, monospace }
  .in::placeholder { opacity: .4 }
  .err { color: var(--red) }
  .view { position: fixed; inset: 0; z-index: 99; display: grid; place-content: center; justify-items: center; gap: 28px; color: #fff }
  .view p { background: #000a; padding: 8px 16px; border-radius: 20px }
  .view i { width: 250px; height: 250px; border: 3px solid #fff; border-radius: 28px; box-shadow: 0 0 0 999px #0008 }
  .view p, .view .btn { z-index: 1 }
  .view .btn { color: var(--text) }
</style>
