<script lang="ts">
  import { untrack, type Snippet } from 'svelte'
  import { fly } from 'svelte/transition'
  import { cubicOut } from 'svelte/easing'
  import { call, fd, nn, plural, ST, type Rec } from './api'
  import { app, toast } from './state.svelte'
  import Icon from './Icon.svelte'

  interface Col { name: string; get: (r: Rec) => string | undefined }
  let { view, st = [], scope = '', cols = [], badge = false, actions, onopen, empty, sts = [], extra, query = $bindable({}) }: {
    view: string; st?: string[]; scope?: string; cols?: Col[]; badge?: boolean
    actions?: Snippet<[string[], () => void]>; onopen?: (r: Rec) => void; empty: [string, string]
    sts?: [string, string][]; extra?: Snippet; query?: Record<string, unknown>
  } = $props()

  let q = $state(''), co = $state(''), pickSt = $state('')
  let rows = $state<Rec[]>([]), total = $state(0), cos = $state<string[]>([]), ready = $state(false)
  let sel = $state<Set<string>>(new Set())
  let end = $state<HTMLElement>()
  let turn = 0, loading = false

  const args = $derived({ view, scope, q, co, st: pickSt ? pickSt.split(',') : st })
  $effect(() => { query = args })

  async function load(reset: boolean) {
    if (!reset && (loading || rows.length >= total)) return
    const t = reset ? ++turn : turn
    loading = true
    try {
      // Au rechargement, on garde la longueur déjà affichée.
      const r = await call('records', { ...args, offset: reset ? 0 : rows.length, limit: reset ? Math.min(Math.max(60, rows.length), 500) : 60 })
      if (t !== turn) return
      rows = reset ? r.rows : [...rows, ...r.rows]
      total = r.total
      ready = true
    } catch (e) { toast(e, true) } finally { if (t === turn) loading = false }
  }
  let last = ''
  $effect(() => {
    const key = JSON.stringify(args)
    app.rev
    const changed = key !== last
    last = key
    untrack(() => {
      if (changed) { rows = []; sel = new Set() }
      const h = setTimeout(() => load(true), changed && ready ? 180 : 0)
      call('companies').then((c) => (cos = c)).catch(() => {})
      return () => clearTimeout(h)
    })
  })
  $effect(() => {
    if (!end) return
    const o = new IntersectionObserver((e) => e[0].isIntersecting && load(false), { rootMargin: '400px' })
    o.observe(end)
    return () => o.disconnect()
  })
  const flip = (id: string) => { const s = new Set(sel); s.has(id) ? s.delete(id) : s.add(id); sel = s }
  async function all() {
    if (sel.size) return void (sel = new Set())
    sel = new Set(await call<string[]>('record_ids', args))
  }
  const clear = () => (sel = new Set())
  const tap = (r: Rec) => (actions ? flip(r.id) : onopen?.(r))
</script>

<div class="bar">
  <label class="search"><Icon name="search" size={16} /><input class="in" type="search" placeholder="N° CAMU, nom ou prénom" bind:value={q} aria-label="Rechercher" /></label>
  <select class="in" bind:value={co} aria-label="Entreprise"><option value="">Toutes les entreprises</option>{#each cos as c}<option>{c}</option>{/each}</select>
  {#if sts.length}<select class="in" bind:value={pickSt} aria-label="Statut">{#each sts as [v, l]}<option value={v}>{l}</option>{/each}</select>{/if}
  {@render extra?.()}
</div>

{#if !ready}
  <div class="card ghost" aria-hidden="true">{#each Array(6) as _}<i></i>{/each}</div>
{:else if !rows.length}
  <div class="card empty"><Icon name={q || co || pickSt ? 'search' : 'check'} size={34} /><b>{q || co || pickSt ? 'Aucun résultat' : empty[0]}</b>{q || co || pickSt ? 'Changez la recherche ou les filtres.' : empty[1]}</div>
{:else}
  <div class="count">
    {#if actions}<button class="btn quiet" onclick={all}>{sel.size ? 'Tout désélectionner' : `Tout sélectionner (${nn(total)})`}</button>{:else}<span class="sub">{plural(total, 'assuré')}</span>{/if}
  </div>
  {#if app.small}
    <ul class="cards">
      {#each rows as r (r.id)}
        <li>
          <button class="card row" class:on={sel.has(r.id)} onclick={() => tap(r)} aria-pressed={actions ? sel.has(r.id) : undefined}>
            {#if actions}<span class="tick" class:on={sel.has(r.id)}>{#if sel.has(r.id)}<Icon name="check" size={16} />{/if}</span>{/if}
            <span class="who">
              <b>{r.nom} {r.prenom}</b>
              <span class="sub num">{r.nc || 'Sans numéro'}</span>
              <span class="sub">{r.co}{#each cols as c}{#if c.get(r)}<span>{' · '}{c.name} {c.get(r)}</span>{/if}{/each}</span>
            </span>
            {#if badge}<span class="badge {ST[r.st]?.[1]}">{ST[r.st]?.[0] ?? r.st}</span>{/if}
          </button>
        </li>
      {/each}
    </ul>
  {:else}
    <div class="card scroll">
      <table>
        <thead><tr>{#if actions}<th class="c"></th>{/if}<th>N° CAMU</th><th>Nom</th><th>Prénom</th><th>Entreprise</th>{#each cols as c}<th>{c.name}</th>{/each}{#if badge}<th>Statut</th>{/if}{#if onopen}<th></th>{/if}</tr></thead>
        <tbody>
          {#each rows as r (r.id)}
            <tr class:on={sel.has(r.id)} class:click={actions || onopen} onclick={() => tap(r)}>
              {#if actions}<td class="c"><input type="checkbox" checked={sel.has(r.id)} onclick={(e) => { e.stopPropagation(); flip(r.id) }} aria-label="Sélectionner {r.nom} {r.prenom}" /></td>{/if}
              <td class="num"><b>{r.nc || '—'}</b></td><td>{r.nom}</td><td>{r.prenom}</td><td>{r.co}</td>
              {#each cols as c}<td class="sub num">{c.get(r) || '—'}</td>{/each}
              {#if badge}<td><span class="badge {ST[r.st]?.[1]}">{ST[r.st]?.[0] ?? r.st}</span></td>{/if}
              {#if onopen}<td class="c"><button class="icon" aria-label="Modifier {r.nom} {r.prenom}" onclick={(e) => { e.stopPropagation(); onopen(r) }}><Icon name="edit" size={16} /></button></td>{/if}
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}
{/if}
<div bind:this={end} style="height:1px"></div>

{#if actions && sel.size}
  <div class="dock" transition:fly={{ y: 80, duration: 260, easing: cubicOut }}>
    <button class="icon" onclick={clear} aria-label="Annuler la sélection"><Icon name="x" /></button>
    <b class="num">{plural(sel.size, 'carte')}</b>
    <span class="acts">{@render actions([...sel], clear)}</span>
  </div>
{/if}

<style>
  .bar { display: flex; gap: 8px; flex-wrap: wrap; margin-bottom: 8px }
  .bar > :global(.in) { width: auto; max-width: 240px }
  .search { flex: 1; min-width: 220px; position: relative }
  .search :global(svg) { position: absolute; left: 11px; top: 50%; translate: 0 -50%; color: var(--sub); pointer-events: none }
  .search .in { padding-left: 34px }
  .count { display: flex; align-items: center; min-height: 34px; margin-bottom: 4px }
  .count .btn { margin-left: -10px }
  .scroll { overflow-x: auto }
  table { width: 100%; border-collapse: collapse }
  th { text-align: left; font-size: 12px; font-weight: 500; color: var(--sub); padding: 10px 14px; white-space: nowrap; border-bottom: 1px solid var(--line) }
  td { padding: 9px 14px; border-bottom: 1px solid var(--line); height: 44px }
  tr:last-child td { border: 0 }
  td b { font-weight: 600 }
  .c { width: 44px; padding-right: 0 }
  .click { cursor: pointer }
  tbody tr:hover { background: var(--hover) }
  tr.on, .row.on { background: var(--acc-soft) }
  .cards { list-style: none; padding: 0; display: grid; gap: 8px }
  .row { width: 100%; display: flex; align-items: center; gap: 12px; padding: 12px 14px; text-align: left; transition: .15s }
  .row:active { scale: .985 }
  .who { flex: 1; min-width: 0; display: grid }
  .who > * { overflow: hidden; text-overflow: ellipsis }
  .who b { font-weight: 600 }
  .who .sub { font-size: 13px }
  .tick { width: 24px; height: 24px; border-radius: 50%; border: 1.5px solid var(--line2); display: grid; place-items: center; flex: none; transition: .15s }
  .tick.on { background: var(--acc); border-color: var(--acc); color: var(--on-acc) }
  .ghost { padding: 6px 14px }
  .ghost i { display: block; height: 20px; margin: 14px 0; border-radius: 4px; background: var(--hover); animation: pulse 1s infinite alternate }
  @keyframes pulse { to { opacity: .4 } }
  .dock { position: fixed; z-index: 20; bottom: 24px; left: calc(50% + var(--nav, 0px) / 2); translate: -50%; display: flex; align-items: center; gap: 8px; padding: 8px 10px 8px 6px; border-radius: 10px; background: var(--solid); border: 1px solid var(--line); box-shadow: var(--lift); white-space: nowrap }
  .acts { display: flex; gap: 8px; margin-left: 14px }
  @media (max-width: 760px) {
    .search { flex: 1 1 100% }
    .bar > :global(.in) { flex: 1; min-width: 0; max-width: none }
    .dock { left: 12px; right: 12px; translate: 0; bottom: calc(76px + env(safe-area-inset-bottom)); border-radius: 16px; flex-wrap: wrap; padding: 8px }
    .acts { flex: 1 1 100%; margin: 0 }
    .acts :global(.btn) { flex: 1; padding-inline: 8px }
  }
</style>
