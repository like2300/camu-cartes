<script lang="ts">
  import { call, plural, fd, nn } from '../lib/api'
  import { app, can, go, toast } from '../lib/state.svelte'
  import Num from '../lib/Num.svelte'
  import Icon from '../lib/Icon.svelte'
  import Report from '../lib/Report.svelte'
  let d = $state<any>(null), report = $state(false), up = $state(false)
  $effect(() => {
    app.rev
    call('dashboard').then((r) => { d = r; requestAnimationFrame(() => (up = true)) }).catch((e) => toast(e, true))
  })
  const R = 52, C = 2 * Math.PI * R
  const left = $derived(d?.stock_in ? Math.max(0, Math.min(100, (d.stock / d.stock_in) * 100)) : 0)
  const tone = $derived(!d ? '' : d.stock <= 0 ? 'red' : d.used > 80 ? 'amber' : 'green')
  const max = $derived(Math.max(1, ...(d?.daily ?? []).map((x: any) => x.n)))
  const flow = $derived((d ? [
    ['En attente', d.waiting, 'amber', 'prod'], ['Prêtes à envoyer', d.done - d.sent, 'green', 'trans'], ['Transmises', d.sent, 'blue', 'trans'],
    ['Rejets en cours', d.rejects, 'red', 'rej'], ['Doublons à décider', d.dups, 'violet', 'dup'],
  ] : []) as [string, number, string, any][])
</script>

{#if d}
  <div class="top">
    <section class="card stock">
      <svg viewBox="0 0 120 120" class={tone} aria-hidden="true"><circle cx="60" cy="60" r={R} /><circle class="v" cx="60" cy="60" r={R} stroke-dasharray={C} stroke-dashoffset={up ? C * (1 - left / 100) : C} opacity={left ? 1 : 0} /></svg>
      <div>
        <span class="sub">Cartes vierges au SRU</span>
        <strong><Num value={d.stock} /></strong>
        <span class="say {tone}">{!d.stock_in && d.stock <= 0 ? 'Aucun stock enregistré' : d.stock <= 0 ? 'Stock épuisé : demandez une dotation' : d.used > 80 ? 'Stock faible' : `${d.used} % du stock utilisé`}</span>
        <span class="sub">Moyens Généraux : {nn(d.stock_mg)}</span>
      </div>
      {#if can('stock')}<button class="btn" onclick={() => go('stock')}>Gérer le stock</button>{/if}
    </section>
    <section class="card day">
      <h3>Cartes produites par jour</h3>
      {#if d.daily.length}
        <div class="bars" role="img" aria-label={d.daily.map((x: any) => `${fd(x.d)} : ${x.n}`).join(', ')}>
          {#each d.daily as x, i (x.d)}<span title="{fd(x.d)} : {plural(x.n, 'carte')}"><em class="num">{nn(x.n)}</em><b><i style="height:{up ? Math.max(3, (x.n / max) * 100) : 0}%;transition-delay:{i * 30}ms"></i></b><small class="num">{fd(x.d).slice(0, 5)}</small></span>{/each}
        </div>
      {:else}<p class="sub none">Les jours de production s'afficheront ici.</p>{/if}
    </section>
  </div>

  <div class="head"><h2>Où en sont les cartes</h2><button class="btn" onclick={() => (report = true)}><Icon name="doc" size={16} />Rapport Word</button></div>
  <div class="flow">
    {#each flow as [l, n, c, p] (l)}
      <button class="card {c}" onclick={() => can(p) && go(p)}><i></i><strong><Num value={n} /></strong><span class="sub">{l}</span></button>
    {/each}
  </div>

  <div class="facts card">
    <div><span class="sub">Assurés reçus</span><b class="num">{nn(d.total)}</b></div>
    <div><span class="sub">Réception → production</span><b>{d.days_prod == null ? '—' : plural(d.days_prod, 'jour')}</b></div>
    <div><span class="sub">Production → livraison</span><b>{d.days_send == null ? '—' : plural(d.days_send, 'jour')}</b></div>
    <div><span class="sub">Rejets au total</span><b class="num">{nn(d.rejects_all)}</b></div>
    <div><span class="sub">Doublons au total</span><b class="num">{nn(d.dups_all)}</b></div>
    <div><span class="sub">Base de référence</span><b class="num">{nn(d.refs)}</b></div>
  </div>

  <div class="head"><h2>Entreprises</h2></div>
  {#if d.companies.length}
    <div class="cos">
      {#each d.companies as c (c.co)}
        {@const p = Math.round((c.done / c.total) * 100)}
        <div class="card co">
          <div class="l"><b>{c.co}</b><span class="num">{p} %</span></div>
          <div class="bar"><i style="width:{up ? p : 0}%"></i></div>
          <div class="sub s">{nn(c.done)} sur {nn(c.total)} produites{#if c.waiting}{' · '}{nn(c.waiting)} en attente{/if}{#if c.rejects}{' · '}{plural(c.rejects, 'rejet')}{/if}{#if c.dups}{' · '}{plural(c.dups, 'doublon')}{/if}{#if c.sent}{' · '}{plural(c.sent, 'transmise')}{/if}</div>
        </div>
      {/each}
    </div>
  {:else}
    <div class="card empty"><Icon name="up" size={34} /><b>Aucun lot pour le moment</b>Importez le fichier Excel d'une entreprise pour commencer.
      {#if can('prod')}<p style="margin-top:16px"><button class="btn pri" onclick={() => (app.importing = true)}>Importer un lot</button></p>{/if}</div>
  {/if}
{/if}
{#if report}<Report onclose={() => (report = false)} />{/if}

<style>
  .top { display: grid; grid-template-columns: minmax(320px, 5fr) 6fr; gap: 14px }
  .stock { display: grid; grid-template-columns: 120px 1fr; gap: 6px 22px; align-items: center; padding: 20px }
  .stock div { display: grid }
  .stock strong { font-size: 40px; font-weight: 600; line-height: 1.15; letter-spacing: -.02em }
  .stock .btn { grid-column: 1 / -1; justify-self: start; margin-top: 8px }
  .stock svg { rotate: -90deg }
  circle { fill: none; stroke: var(--line); stroke-width: 11 }
  .v { stroke: var(--c); stroke-linecap: round; transition: stroke-dashoffset 1.1s var(--ease) }
  .say { color: var(--c); font-weight: 500 }
  .day { padding: 18px 20px; display: flex; flex-direction: column; min-height: 210px }
  .bars { flex: 1; display: flex; gap: 8px; margin-top: 14px }
  .bars span { flex: 1; max-width: 56px; display: flex; flex-direction: column; align-items: center; min-width: 0 }
  .bars b { flex: 1; width: 100%; display: flex; align-items: flex-end }
  .bars i { width: 100%; background: var(--acc); border-radius: 4px 4px 0 0; transition: height .8s var(--ease) }
  .bars em { font-style: normal; font-size: 11px; color: var(--sub) }
  .bars small { font-size: 11px; color: var(--sub); margin-top: 5px }
  .none { margin: auto }
  .flow { display: grid; grid-template-columns: repeat(5, 1fr); gap: 10px }
  .flow button { display: grid; justify-items: start; align-content: start; text-align: left; padding: 14px 16px; transition: .15s }
  .flow button:hover { background: var(--hover) } .flow button:active { scale: .985 }
  .flow i { width: 22px; height: 4px; border-radius: 2px; background: var(--c); margin-bottom: 8px }
  .flow strong { font-size: 26px; font-weight: 600; line-height: 1.2 }
  .facts { display: grid; grid-template-columns: repeat(6, auto); justify-content: space-between; gap: 14px; padding: 14px 18px; margin-top: 10px }
  .facts div { display: grid } .facts .sub { font-size: 12px } .facts b { font-weight: 600 }
  .cos { display: grid; grid-template-columns: repeat(auto-fill, minmax(320px, 1fr)); gap: 10px }
  .co { padding: 14px 16px }
  .l { display: flex; justify-content: space-between; gap: 10px } .l b { font-weight: 600; overflow: hidden; text-overflow: ellipsis }
  .bar { height: 5px; border-radius: 3px; background: var(--line); margin: 9px 0; overflow: hidden }
  .bar i { display: block; height: 100%; border-radius: 3px; background: var(--acc); transition: width .9s var(--ease) }
  .s { font-size: 13px }
  @media (max-width: 1050px) { .facts { grid-template-columns: repeat(3, 1fr) } .top { grid-template-columns: 1fr } }
  @media (max-width: 760px) {
    .stock { grid-template-columns: 104px 1fr; gap: 6px 18px }
    .stock .btn { justify-self: stretch }
    .bars { gap: 6px } .bars span:nth-last-child(n + 8) { display: none }
    .flow { grid-template-columns: 1fr 1fr } .flow button:first-child { grid-column: 1 / -1 }
    .facts { grid-template-columns: 1fr 1fr }
    .cos { grid-template-columns: 1fr }
  }
</style>
