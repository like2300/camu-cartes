<script lang="ts">
  import { fade, fly } from 'svelte/transition'
  import { cubicOut } from 'svelte/easing'
  import { app, can, go, lock, PAGES, type Page } from './lib/state.svelte'
  import { boot, installUpdate, upd } from './lib/system.svelte'
  import Icon from './lib/Icon.svelte'
  import Sheet from './lib/Sheet.svelte'
  import Import from './lib/Import.svelte'
  import Welcome from './views/Welcome.svelte'
  import Lock from './views/Lock.svelte'
  import Home from './views/Home.svelte'
  import Work from './views/Work.svelte'
  import Stock from './views/Stock.svelte'
  import History from './views/History.svelte'
  import Settings from './views/Settings.svelte'

  let fatal = $state(''), showUpd = $state(false)
  boot().catch((e) => (fatal = String(e)))
  const pages = $derived(app.st?.me ? PAGES.filter((p) => can(p.id)) : [])
  const bottom = $derived(pages.slice(0, 4))
  const rest = $derived(pages.slice(4))
  const title = $derived(app.page === 'set' ? 'Réglages' : app.page === 'more' ? 'Plus' : PAGES.find((p) => p.id === app.page)!.name)
  const badge = (p: Page) => app.st?.badges?.[p] ?? 0
  const y = $derived(app.st?.sync)
  const mb = (n: number) => (n / 1048576).toFixed(1).replace('.', ',')
</script>

{#if fatal}
  <div class="empty" style="padding-top:30vh"><Icon name="warn" size={34} /><b>L'application ne peut pas démarrer</b><span class="sel">{fatal}</span></div>
{:else if app.st && !app.st.ready}
  <div class="shell full"><Welcome /></div>
{:else if app.st && !app.st.me}
  <div class="shell full" in:fade={{ duration: 200 }}><Lock /></div>
{:else if app.st}
  <div class="shell" class:small={app.small} style:--nav={app.small ? '0px' : '248px'} in:fade={{ duration: 220 }}>
    {#if !app.small}
      <nav aria-label="Pages">
        <div class="brand"><img src="/logo.png" alt="" /><b>CAMU Cartes</b></div>
        {#if can('prod')}<button class="btn pri imp" onclick={() => (app.importing = true)}><Icon name="up" size={18} />Importer un lot</button>{/if}
        {#each pages as p (p.id)}<button class="item" class:on={app.page === p.id} aria-current={app.page === p.id ? 'page' : undefined} onclick={() => go(p.id)}><Icon name={p.icon} /><span>{p.name}</span>{#if badge(p.id)}<em class="num">{badge(p.id) > 999 ? '999+' : badge(p.id)}</em>{/if}</button>{/each}
        <div class="low">
          {#if app.update}<button class="item new" onclick={() => (showUpd = true)}><Icon name="down" /><span>Mise à jour {app.update.version}</span></button>{/if}
          <button class="item" class:on={app.page === 'set'} onclick={() => go('set')}><Icon name="gear" /><span>Réglages</span>{#if y?.error}<i class="dot red"></i>{/if}</button>
          <button class="item" onclick={lock} title="Verrouiller"><Icon name="lock" /><span>{app.st.me!.name}</span></button>
        </div>
      </nav>
    {/if}
    <main>
      <header>
        <h1>{title}</h1>
        {#if app.small}
          {#if y?.on}<span class="icon" class:spin={y.busy} style:color={y.error ? 'var(--red)' : ''} title={y.error ?? 'Synchronisé'}><Icon name={y.error ? 'warn' : 'sync'} /></span>{/if}
          {#if can('prod') && (app.page === 'db' || app.page === 'prod')}<button class="icon add" onclick={() => (app.importing = true)} aria-label="Importer un lot"><Icon name="plus" size={22} /></button>{/if}
        {/if}
      </header>
      {#if app.small && app.update && app.page === 'db'}<button class="note green upd" onclick={() => (showUpd = true)}><Icon name="down" /><span><b>Version {app.update.version} disponible</b><br />Touchez pour l'installer.</span></button>{/if}
      {#key app.page}
        <div in:fly={{ y: 14, duration: 280, easing: cubicOut }}>
          {#if app.page === 'db'}<Home />
          {:else if app.page === 'stock'}<Stock />
          {:else if app.page === 'hist'}<History />
          {:else if app.page === 'set'}<Settings />
          {:else if app.page === 'more'}
            <div class="card">
              {#each rest as p (p.id)}<button class="m" onclick={() => go(p.id)}><Icon name={p.icon} size={24} /><span>{p.name}</span>{#if badge(p.id)}<em class="num">{badge(p.id)}</em>{/if}<Icon name="right" size={18} /></button>{/each}
              <button class="m" onclick={() => go('set')}><Icon name="gear" size={24} /><span>Réglages</span><Icon name="right" size={18} /></button>
            </div>
            <div class="card" style="margin-top:14px"><button class="m" onclick={lock}><Icon name="lock" size={24} /><span>Verrouiller<br /><span class="sub" style="font-size:13px">{app.st.me!.name}</span></span></button></div>
          {:else}<Work page={app.page} />{/if}
        </div>
      {/key}
    </main>
    {#if app.small}
      <nav class="tabbar" aria-label="Pages">
        {#each bottom as p (p.id)}<button class:on={app.page === p.id} aria-current={app.page === p.id ? 'page' : undefined} onclick={() => go(p.id)}><span class="pill"><Icon name={p.icon} size={22} />{#if badge(p.id)}<i></i>{/if}</span>{p.short ?? p.name}</button>{/each}
        <button class:on={app.page === 'more' || app.page === 'set' || rest.some((p) => p.id === app.page)} onclick={() => go('more')}><span class="pill"><Icon name="more" size={22} />{#if rest.some((p) => badge(p.id)) || app.update}<i></i>{/if}</span>Plus</button>
      </nav>
    {/if}
  </div>
{/if}

{#if app.importing && app.st?.me}<Import />{/if}
{#if showUpd && app.update}
  <Sheet title="Version {app.update.version}" onclose={() => (showUpd = false)}>
    <p style="white-space:pre-line">{app.update.notes || 'Améliorations et corrections.'}</p>
    <p class="sub" style="margin-top:10px">Vos données restent en place.</p>
    {#if upd.busy}<div class="prog"><i style="width:{upd.total ? (upd.done / upd.total) * 100 : 5}%"></i></div><p class="sub num">{mb(upd.done)} Mo{upd.total ? ` sur ${mb(upd.total)}` : ''}</p>{/if}
    {#snippet actions()}<button class="btn" onclick={() => (showUpd = false)}>Plus tard</button><button class="btn pri" onclick={installUpdate} disabled={upd.busy}>{upd.busy ? 'Téléchargement…' : 'Installer'}</button>{/snippet}
  </Sheet>
{/if}
<div class="toasts" aria-live="polite">{#each app.toasts as t (t.id)}<div class:bad={t.bad} in:fly={{ y: 30, duration: 240, easing: cubicOut }} out:fade={{ duration: 140 }}><Icon name={t.bad ? 'warn' : 'check'} size={18} /><span>{t.text}</span></div>{/each}</div>

<style>
  .shell { height: 100%; display: flex }
  .full { display: block }
  nav:not(.tabbar) { width: 248px; flex: none; display: flex; flex-direction: column; gap: 2px; padding: 14px 8px 10px; overflow-y: auto }
  .brand { display: flex; align-items: center; gap: 10px; padding: 0 10px 14px; font-size: 15px } .brand b { font-weight: 600 } .brand img { height: 34px; background: #fff; border-radius: 6px; padding: 3px }
  .imp { margin: 0 6px 12px }
  .item { position: relative; display: flex; align-items: center; gap: 14px; min-height: 38px; padding: 6px 12px; border-radius: 6px; text-align: left; transition: background .12s }
  .item span { flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap }
  .item:hover { background: var(--hover) } .item.on { background: var(--press); font-weight: 600 }
  .item::before { content: ''; position: absolute; left: 0; width: 3px; height: 0; border-radius: 2px; background: var(--acc); transition: height .28s var(--ease) } .item.on::before { height: 17px }
  .item.on :global(svg) { color: var(--acc-text) }
  .new { color: var(--acc-text); font-weight: 600 }
  em { font-style: normal; font-size: 12px; font-weight: 500; color: var(--acc-text); background: var(--acc-soft); padding: 1px 8px; border-radius: 10px }
  .low { margin-top: auto; padding-top: 12px; display: grid; gap: 2px } .dot { width: 8px; height: 8px; border-radius: 50%; background: var(--c) }
  main { flex: 1; min-width: 0; overflow: auto; padding: 26px 36px 110px; background: color-mix(in srgb, var(--solid) 55%, transparent); border-left: 1px solid var(--line) }
  main > :global(*) { max-width: 1180px; margin-inline: auto }
  header { display: flex; align-items: center; gap: 4px; margin-bottom: 18px } header h1 { flex: 1 }
  .small { flex-direction: column }
  .small main { border: 0; background: none; padding: calc(14px + env(safe-area-inset-top)) 16px 150px }
  .small header { margin-bottom: 14px; min-height: 44px }
  .add { background: var(--acc); color: var(--on-acc) !important }
  .upd { width: 100%; text-align: left }
  .tabbar { position: fixed; inset: auto 0 0; z-index: 15; display: flex; padding: 6px 4px calc(6px + env(safe-area-inset-bottom)); background: var(--solid); border-top: 1px solid var(--line) }
  .tabbar button { flex: 1; display: grid; justify-items: center; gap: 2px; font-size: 12px; color: var(--sub); min-width: 0 }
  .pill { position: relative; width: 58px; height: 32px; border-radius: 16px; display: grid; place-items: center; transition: .25s var(--ease) }
  .tabbar .on { color: var(--text); font-weight: 600 } .tabbar .on .pill { background: var(--acc-soft); color: var(--acc-text) } .tabbar button:active .pill { scale: .92 }
  .pill i { position: absolute; top: 5px; right: 15px; width: 8px; height: 8px; border-radius: 50%; background: var(--acc); border: 1.5px solid var(--solid) }
  .m { width: 100%; display: flex; align-items: center; gap: 16px; padding: 16px; text-align: left; border-bottom: 1px solid var(--line) } .m:last-child { border: 0 } .m:active { background: var(--hover) } .m > span { flex: 1; font-size: 16px } .m > :global(svg:first-child) { color: var(--acc-text) } .m > :global(svg:last-child:not(:first-child)) { color: var(--sub) }
  .toasts { position: fixed; z-index: 60; bottom: 24px; right: 24px; display: grid; gap: 8px; pointer-events: none }
  .toasts div { display: flex; align-items: center; gap: 10px; max-width: 420px; padding: 12px 16px; border-radius: 8px; background: var(--solid); border: 1px solid var(--line); box-shadow: var(--lift) } .toasts :global(svg) { flex: none; color: var(--acc-text) } .toasts .bad :global(svg) { color: var(--red) }
  .prog { height: 5px; border-radius: 3px; background: var(--line); margin: 18px 0 8px; overflow: hidden } .prog i { display: block; height: 100%; background: var(--acc); transition: width .2s }
  @media (max-width: 760px) { .toasts { left: 16px; right: 16px; bottom: calc(86px + env(safe-area-inset-bottom)) } .toasts div { max-width: none; border-radius: 14px } }
</style>
