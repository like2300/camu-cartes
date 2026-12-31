<script lang="ts">
  import { call, save, today } from './api'
  import { app, toast } from './state.svelte'
  import Sheet from './Sheet.svelte'
  let { onclose }: { onclose: () => void } = $props()
  let date = $state(today()), period = $state('tout'), author = $state(app.st?.me?.name ?? ''), obs = $state('')
  let cos = $state<string[]>([]), all = $state<string[]>([]), busy = $state(false)
  call('companies').then((c) => (all = c))
  async function make() {
    busy = true
    try {
      if (await save(await call('export_report', { date, period, author, obs, cos: $state.snapshot(cos) }))) { toast('Rapport enregistré'); onclose() }
    } catch (e) { toast(e, true) }
    busy = false
  }
</script>

<Sheet title="Rapport de production" {onclose}>
  <div class="two">
    <label class="field"><span>Date du rapport</span><input class="in" type="date" bind:value={date} /></label>
    <label class="field"><span>Période</span><select class="in" bind:value={period}><option value="tout">Toutes les données</option><option value="jour">Ce jour</option><option value="semaine">Cette semaine</option><option value="mois">Ce mois</option></select></label>
  </div>
  {#if all.length}
    <div class="field"><span>Entreprises <span class="sub">(aucune cochée = toutes)</span></span>
      <div class="list card">{#each all as c (c)}<label><input type="checkbox" value={c} bind:group={cos} />{c}</label>{/each}</div></div>
  {/if}
  <label class="field"><span>Rédigé par</span><input class="in" bind:value={author} /></label>
  <label class="field"><span>Observations</span><textarea class="in" bind:value={obs}></textarea></label>
  {#snippet actions()}<button class="btn" onclick={onclose}>Annuler</button><button class="btn pri" onclick={make} disabled={busy}>{busy ? 'Création…' : 'Créer le rapport'}</button>{/snippet}
</Sheet>

<style>
  .list { max-height: 170px; overflow: auto; padding: 6px }
  .list label { display: flex; gap: 10px; align-items: center; padding: 7px 8px; border-radius: 4px }
  .list label:hover { background: var(--hover) }
</style>
