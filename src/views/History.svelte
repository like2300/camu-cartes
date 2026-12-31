<script lang="ts">
  import { call, fd, nn, plural } from '../lib/api'
  import { app, toast } from '../lib/state.svelte'
  import Icon from '../lib/Icon.svelte'
  const T: Record<string, [string, string, string]> = { import: ['Import', 'up', 'blue'], production: ['Production', 'card', 'green'], rejet: ['Rejet', 'reject', 'red'], transmission: ['Transmission', 'send', 'blue'], base: ['Base', 'people', 'grey'], stock: ['Stock', 'box', 'amber'] }
  let type = $state(''), co = $state(''), from = $state(''), to = $state(''), r = $state<any>(null), cos = $state<string[]>([])
  call('companies').then((c) => (cos = c)).catch(() => {})
  const get = (offset = 0) => call('history', { type, co, from, to, offset })
  $effect(() => { app.rev; get().then((x) => (r = x)).catch((e) => toast(e, true)) })
  async function more() { const x = await get(r.rows.length); r = { total: x.total, rows: [...r.rows, ...x.rows] } }
  const days = $derived.by(() => {
    const m: [string, any[]][] = []
    for (const e of r?.rows ?? []) { if (m.at(-1)?.[0] !== e.date) m.push([e.date, []]); m.at(-1)![1].push(e) }
    return m
  })
</script>

<div class="bar">
  <select class="in" bind:value={type} aria-label="Type"><option value="">Tous les types</option>{#each Object.entries(T) as [k, v] (k)}<option value={k}>{v[0]}</option>{/each}</select>
  <select class="in" bind:value={co} aria-label="Entreprise"><option value="">Toutes les entreprises</option>{#each cos as c (c)}<option>{c}</option>{/each}</select>
  <label>Du <input class="in" type="date" bind:value={from} /></label><label>au <input class="in" type="date" bind:value={to} /></label>
</div>
{#if r && !r.total}<div class="card empty" style="margin-top:16px"><Icon name="clock" size={34} /><b>Aucun événement</b>Chaque action importante est notée ici.</div>{/if}
{#each days as [d, list], i (d + i)}
  <h3>{fd(d)}</h3>
  <div class="card">
    {#each list as e (e.id)}
      <div class="ev"><span class="ic {T[e.type]?.[2] ?? 'grey'}"><Icon name={T[e.type]?.[1] ?? 'doc'} size={18} /></span><span class="w"><b>{e.detail}</b><span class="sub">{[e.company !== '--' ? e.company : '', e.by].filter(Boolean).join(' · ')}</span></span>{#if e.nb > 0}<span class="num sub">{nn(e.nb)}</span>{/if}</div>
    {/each}
  </div>
{/each}
{#if r && r.rows.length < r.total}<p style="text-align:center;margin-top:16px"><button class="btn" onclick={more}>Afficher la suite ({plural(r.total - r.rows.length, 'événement')})</button></p>{/if}

<style>
  .bar { display: flex; gap: 10px; flex-wrap: wrap; align-items: center } .bar .in { width: auto } label { display: flex; align-items: center; gap: 8px }
  h3 { margin: 22px 0 8px; color: var(--sub); font-weight: 500 }
  .ev { display: flex; align-items: center; gap: 14px; padding: 11px 16px; border-bottom: 1px solid var(--line) } .ev:last-child { border: 0 }
  .ic { width: 36px; height: 36px; border-radius: 50%; display: grid; place-items: center; flex: none; color: var(--c); background: color-mix(in srgb, var(--c) 12%, transparent) }
  .w { flex: 1; display: grid; min-width: 0 } .w b { font-weight: 500; overflow-wrap: anywhere } .w .sub { font-size: 13px }
  @media (max-width: 760px) { .bar { display: grid; grid-template-columns: 1fr 1fr } .bar .in { width: 100%; min-width: 0 } label { display: grid; gap: 4px; font-size: 13px; color: var(--sub) } }
</style>
