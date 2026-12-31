<script lang="ts">
  import { fly } from 'svelte/transition'
  import { cubicOut } from 'svelte/easing'
  import { call } from '../lib/api'
  import { app } from '../lib/state.svelte'
  import Icon from '../lib/Icon.svelte'
  import PinPad from '../lib/PinPad.svelte'
  import Join from '../lib/Join.svelte'

  const intro = [
    { icon: 'card', t: 'Suivez chaque carte', d: "De la réception du fichier de l'entreprise jusqu'à la livraison." },
    { icon: 'box', t: 'Gardez un œil sur le stock', d: 'Production, rejets et réimpressions retirent les cartes du stock pour vous.' },
    { icon: 'sync', t: 'Travaillez partout', d: 'Ordinateur et téléphone partagent les mêmes données. Elles sont chiffrées, et tout marche aussi sans Internet.' },
  ]
  let step = $state<'intro' | 'choice' | 'name' | 'pin' | 'again' | 'join'>('intro')
  let i = $state(0), dir = $state(1)
  let name = $state(''), pin = '', error = $state(''), busy = $state(false)
  const to = (s: typeof step, d = 1) => { dir = d; error = ''; step = s }
  const next = () => { dir = 1; if (i < 2) i++; else to('choice') }

  async function first(p: string) { pin = p; to('again') }
  async function second(p: string) {
    if (p !== pin) { to('pin', -1); error = 'Les deux codes sont différents. Recommencez.'; return }
    busy = true
    try { app.st = await call('setup', { name, pin }) } catch (e) { to('pin', -1); error = String(e) }
    busy = false
  }
  let x0 = 0
  const swipe = (e: TouchEvent) => {
    const d = e.changedTouches[0].clientX - x0
    if (step !== 'intro' || Math.abs(d) < 50) return
    if (d < 0) next()
    else if (i) { dir = -1; i-- }
  }
</script>

<div class="wrap" role="presentation" ontouchstart={(e) => (x0 = e.touches[0].clientX)} ontouchend={swipe}>
  <img src="/logo.png" alt="CAMU" />
  <div class="stage">
    {#key step + i}
      <section in:fly={{ x: 60 * dir, duration: 380, easing: cubicOut }}>
        {#if step === 'intro'}
          <div class="art"><span class="halo"></span><span class="halo b"></span><Icon name={intro[i].icon} size={64} /></div>
          <h1>{intro[i].t}</h1>
          <p class="sub">{intro[i].d}</p>
        {:else if step === 'choice'}
          <h1>Comment voulez‑vous commencer ?</h1>
          <button class="card opt" onclick={() => to('name')}><Icon name="plus" size={26} /><span><b>Créer un espace</b><span class="sub">C'est le premier appareil de votre service.</span></span><Icon name="right" /></button>
          <button class="card opt" onclick={() => to('join')}><Icon name="qr" size={26} /><span><b>Rejoindre un espace</b><span class="sub">Un autre appareil utilise déjà CAMU Cartes.</span></span><Icon name="right" /></button>
        {:else if step === 'name'}
          <h1>Votre nom</h1>
          <p class="sub">Vous serez l'administrateur de cet espace.</p>
          <form onsubmit={(e) => { e.preventDefault(); if (name.trim()) to('pin') }}>
            <!-- svelte-ignore a11y_autofocus -->
            <input class="in" bind:value={name} placeholder="Nom et prénom" aria-label="Votre nom" autofocus maxlength="60" />
            <button class="btn pri" disabled={!name.trim()}>Continuer</button>
          </form>
        {:else if step === 'pin' || step === 'again'}
          <h1>{step === 'pin' ? 'Créez votre code PIN' : 'Tapez-le encore une fois'}</h1>
          <p class="sub">{step === 'pin' ? '6 chiffres. Évitez 123456 ou 000000.' : 'Pour être sûr de ne pas vous tromper.'}</p>
          <PinPad onpin={step === 'pin' ? first : second} {error} {busy} />
        {:else}
          <Join />
        {/if}
      </section>
    {/key}
  </div>
  <nav>
    {#if step === 'intro'}
      <div class="dots" aria-hidden="true">{#each intro as _, k}<i class:on={k === i}></i>{/each}</div>
      <button class="btn pri" onclick={next}>{i < 2 ? 'Suivant' : 'Commencer'}</button>
      <button class="btn quiet" onclick={() => to('choice')}>Passer</button>
    {:else if step !== 'choice'}
      <button class="btn quiet" onclick={() => to(step === 'again' ? 'pin' : step === 'pin' ? 'name' : 'choice', -1)}><Icon name="left" size={16} />Retour</button>
    {/if}
  </nav>
</div>

<style>
  .wrap { height: 100%; overflow: hidden auto; display: flex; flex-direction: column; align-items: center; padding: calc(28px + env(safe-area-inset-top)) 24px calc(24px + env(safe-area-inset-bottom)) }
  img { height: 64px; background: #fff; border-radius: 12px; padding: 6px }
  .stage { flex: 1; width: 100%; max-width: 440px; display: grid; align-items: center; padding: 20px 0 }
  section { text-align: center; display: grid; gap: 10px; justify-items: center }
  h1 { font-size: 26px; text-wrap: balance }
  p { font-size: 16px; text-wrap: pretty; margin-bottom: 10px }
  .art { position: relative; width: 190px; height: 190px; display: grid; place-items: center; color: var(--acc); margin-bottom: 18px }
  .halo { position: absolute; inset: 0; border-radius: 44px; background: var(--acc-soft); animation: turn 14s linear infinite }
  .halo.b { inset: 18px; animation-direction: reverse; animation-duration: 10s }
  @keyframes turn { to { rotate: 1turn } }
  .opt { width: 100%; display: flex; align-items: center; gap: 16px; padding: 18px; text-align: left; transition: .15s }
  .opt:hover { background: var(--hover) } .opt:active { scale: .985 }
  .opt > :global(svg:first-child) { color: var(--acc) }
  .opt > span { flex: 1; display: grid }
  .opt b { font-size: 16px; font-weight: 600 }
  form { width: 100%; display: grid; gap: 14px }
  nav { display: grid; gap: 8px; width: 100%; max-width: 300px }
  .dots { display: flex; justify-content: center; gap: 8px; margin-bottom: 12px }
  .dots i { width: 8px; height: 8px; border-radius: 4px; background: var(--line2); transition: .3s var(--ease) }
  .dots i.on { width: 24px; background: var(--acc) }
</style>
