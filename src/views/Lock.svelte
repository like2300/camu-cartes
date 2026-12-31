<script lang="ts">
  import { fly, scale } from 'svelte/transition'
  import { cubicOut } from 'svelte/easing'
  import { call } from '../lib/api'
  import { app, firstPage, can, syncNow } from '../lib/state.svelte'
  import PinPad from '../lib/PinPad.svelte'
  import Icon from '../lib/Icon.svelte'
  const users = $derived(app.st?.users ?? [])
  let id = $state(localStorage.getItem('last') ?? '')
  const me = $derived(users.find((u) => u.id === id) ?? (users.length === 1 ? users[0] : undefined))
  let error = $state(''), busy = $state(false)
  const ini = (n: string) => n.split(/\s+/).slice(0, 2).map((x) => x[0]).join('').toUpperCase()
  async function enter(pin: string) {
    busy = true; error = ''
    try {
      const st = await call('login', { id: me!.id, pin })
      localStorage.setItem('last', me!.id)
      app.st = st
      if (!can(app.page) || app.page === 'more') app.page = firstPage()
      syncNow()
    } catch (e) { error = String(e) }
    busy = false
  }
</script>

<div class="wrap">
  {#if me}
    <div class="one" in:scale={{ start: 0.96, duration: 260, easing: cubicOut }}>
      <span class="av big">{ini(me.name)}</span>
      <h1>{me.name}</h1>
      <p class="sub">Entrez votre code PIN</p>
      <PinPad onpin={enter} {error} {busy} />
      {#if users.length > 1}<button class="btn quiet" onclick={() => { id = ''; error = '' }}>Changer de compte</button>{/if}
    </div>
  {:else}
    <div class="many" in:fly={{ y: 20, duration: 260, easing: cubicOut }}>
      <img src="/logo.png" alt="CAMU" />
      <h1>Qui êtes-vous ?</h1>
      {#each users as u (u.id)}
        <button class="card" onclick={() => (id = u.id)}><span class="av">{ini(u.name)}</span><span><b>{u.name}</b><span class="sub">{u.role === 'admin' ? 'Administrateur' : 'Utilisateur'}</span></span><Icon name="right" /></button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .wrap { height: 100%; overflow: auto; display: grid; place-items: center; padding: calc(20px + env(safe-area-inset-top)) 20px calc(20px + env(safe-area-inset-bottom)) }
  .one { display: grid; justify-items: center; gap: 4px }
  .one > .sub { margin-bottom: 8px } .one > .btn { margin-top: 18px }
  h1 { font-size: 24px; text-align: center }
  .av { width: 44px; height: 44px; border-radius: 50%; display: grid; place-items: center; background: var(--acc-soft); color: var(--acc-text); font-weight: 600; flex: none }
  .big { width: 88px; height: 88px; font-size: 30px; margin-bottom: 10px }
  .many { width: min(380px, 100%); display: grid; gap: 10px }
  .many h1 { margin: 10px 0 14px }
  img { height: 64px; justify-self: center; background: #fff; border-radius: 12px; padding: 6px }
  .many button { display: flex; align-items: center; gap: 14px; padding: 12px 16px; text-align: left; transition: .15s }
  .many button:hover { background: var(--hover) }
  .many button > span:nth-child(2) { flex: 1; display: grid }
  .many b { font-weight: 600 }
</style>
