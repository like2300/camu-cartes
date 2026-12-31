<script lang="ts">
  import { call, fd, nn, today } from '../lib/api'
  import { act, app, toast } from '../lib/state.svelte'
  import Num from '../lib/Num.svelte'
  import Icon from '../lib/Icon.svelte'
  import Sheet from '../lib/Sheet.svelte'
  let s = $state<any>(null), src = $state<'sru' | 'mg'>('sru')
  $effect(() => { app.rev; call('stock').then((r) => (s = r)).catch((e) => toast(e, true)) })
  let form = $state<null | { cmd: string; title: string; id?: string; src?: string }>(null)
  let qty = $state<number | undefined>(), date = $state(''), motif = $state(''), obs = $state('')
  function open(cmd: string, title: string, m?: any) { qty = m?.q; date = m?.date ?? today(); motif = m?.motif ?? ''; obs = m?.obs ?? ''; form = { cmd, title, id: m?.id, src } }
  async function ok() { if ((await act(form!.cmd, { ...$state.snapshot(form!), qty, date, motif, obs }, 'Stock mis à jour')) !== undefined) form = null }
  let kill = $state<any>(null)
  const name = (m: any) => (src === 'mg' ? (m.t === 'e' ? 'Réception' : 'Dotation au SRU') : m.t === 'e' ? 'Dotation reçue' : 'Consommation')
  const share = (x: any) => (x.in ? Math.max(0, Math.min(100, (x.now / x.in) * 100)) : 0)
</script>

{#if s}
  <div class="pair">
    <section class="card">
      <span class="sub">Service Relation Users</span><strong><Num value={s.sru.now} /></strong><span class="sub">Reçu {nn(s.sru.in)} · Consommé {nn(s.sru.out)}</span>
      <div class="bar"><i style="width:{share(s.sru)}%"></i></div>
      <button class="btn pri" onclick={() => open('stock_grant', 'Doter le SRU')}><Icon name="right" size={16} />Doter le SRU</button>
    </section>
    <section class="card">
      <span class="sub">Moyens Généraux</span><strong><Num value={s.mg.now} /></strong><span class="sub">Reçu {nn(s.mg.in)} · Donné au SRU {nn(s.mg.out)}</span>
      <div class="bar"><i style="width:{share(s.mg)}%"></i></div>
      <button class="btn" onclick={() => open('stock_receive', 'Réception du fournisseur')}><Icon name="plus" size={16} />Enregistrer une réception</button>
    </section>
  </div>
  <div class="head"><h2>Mouvements</h2>
    <div class="seg" role="tablist"><button role="tab" aria-selected={src === 'sru'} class:on={src === 'sru'} onclick={() => (src = 'sru')}>SRU</button><button role="tab" aria-selected={src === 'mg'} class:on={src === 'mg'} onclick={() => (src = 'mg')}>Moyens Généraux</button></div>
  </div>
  {#if s[src].moves.length}
    <div class="card list">
      {#each s[src].moves as m (m.id)}
        <div>
          <span class="q num {m.t === 'e' ? 'green' : 'grey'}">{m.t === 'e' ? '+' : '−'}{nn(m.q)}</span>
          <span class="w"><b>{name(m)}</b><span class="sub">{[fd(m.date), m.motif, m.obs].filter(Boolean).join(' · ')}</span></span>
          <span class="after"><span class="sub">Reste</span><span class="num">{nn(m.after)}</span></span>
          {#if src === 'mg' || m.t === 'e'}<span class="b"><button class="icon" aria-label="Modifier" onclick={() => open('stock_edit', 'Modifier le mouvement', m)}><Icon name="edit" size={16} /></button><button class="icon" aria-label="Supprimer" onclick={() => (kill = m)}><Icon name="trash" size={16} /></button></span>{:else}<span class="b sub auto">Auto</span>{/if}
        </div>
      {/each}
    </div>
  {:else}<div class="card empty"><Icon name="box" size={34} /><b>Aucun mouvement</b>Enregistrez une réception, puis dotez le SRU.</div>{/if}
{/if}

{#if form}
  <Sheet title={form.title} onclose={() => (form = null)}>
    {#if form.cmd === 'stock_grant'}<p class="sub" style="margin-bottom:14px">{nn(s.mg.now)} cartes disponibles aux Moyens Généraux.</p>{/if}
    <div class="two">
      <label class="field"><span>Quantité</span><input class="in num" type="number" inputmode="numeric" min="1" step="1" bind:value={qty} /></label>
      <label class="field"><span>Date</span><input class="in" type="date" bind:value={date} /></label>
    </div>
    {#if form.cmd !== 'stock_grant'}<label class="field"><span>{form.cmd === 'stock_receive' ? 'Référence de la commande' : 'Motif'}</span><input class="in" bind:value={motif} placeholder={form.cmd === 'stock_receive' ? 'Ex. : commande 2026-01' : ''} /></label>{/if}
    <label class="field"><span>Observations</span><input class="in" bind:value={obs} placeholder="Facultatif" /></label>
    {#snippet actions()}<button class="btn" onclick={() => (form = null)}>Annuler</button><button class="btn pri" onclick={ok} disabled={!qty || qty < 1}>Enregistrer</button>{/snippet}
  </Sheet>
{/if}
{#if kill}
  <Sheet title="Supprimer ce mouvement ?" onclose={() => (kill = null)}>
    <p>{name(kill)} de {nn(kill.q)} cartes, le {fd(kill.date)}. Le stock sera recalculé.{#if name(kill).startsWith('Dotation')}{' '}Une dotation est notée dans les deux stocks : supprimez aussi l'autre ligne.{/if}</p>
    {#snippet actions()}<button class="btn" onclick={() => (kill = null)}>Annuler</button><button class="btn bad" onclick={async () => { await act('stock_delete', { id: kill.id, src }, 'Mouvement supprimé'); kill = null }}>Supprimer</button>{/snippet}
  </Sheet>
{/if}

<style>
  .pair { display: grid; grid-template-columns: 1fr 1fr; gap: 14px }
  section { padding: 20px; display: grid; justify-items: start }
  strong { font-size: 38px; font-weight: 600; line-height: 1.2; letter-spacing: -.02em }
  .bar { width: 100%; height: 5px; border-radius: 3px; background: var(--line); margin: 12px 0 16px; overflow: hidden }
  .bar i { display: block; height: 100%; background: var(--acc); border-radius: 3px; transition: width .8s var(--ease) }
  .seg { display: flex; padding: 3px; border-radius: 8px; background: var(--hover) }
  .seg button { padding: 5px 12px; border-radius: 6px; color: var(--sub); transition: .15s }
  .seg .on { background: var(--solid); color: var(--text); box-shadow: 0 1px 3px #0002 }
  .list > div { display: flex; align-items: center; gap: 14px; padding: 9px 16px; border-bottom: 1px solid var(--line); min-height: 56px }
  .list > div:last-child { border: 0 }
  .q { min-width: 76px; font-weight: 600; font-size: 16px; color: var(--c) }
  .w { flex: 1; display: grid; min-width: 0 } .w b { font-weight: 500 } .w .sub { font-size: 13px }
  .after { display: grid; text-align: right; font-size: 13px }
  .b { width: 72px; text-align: right; white-space: nowrap } .auto { font-size: 12px }
  @media (max-width: 760px) {
    .pair { grid-template-columns: 1fr } section .btn { width: 100% } .head { flex-wrap: wrap }
    .q { min-width: 58px } .list > div { gap: 10px; padding: 9px 12px } .b { width: auto; display: flex } .b .icon { width: 36px } .auto { display: none }
  }
</style>
