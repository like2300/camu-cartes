<script lang="ts">
  import { ST, type Rec } from './api'
  import { act } from './state.svelte'
  import Sheet from './Sheet.svelte'
  let { rec, onclose }: { rec: Rec; onclose: () => void } = $props()
  const init = () => ({ id: rec.id, nc: rec.nc, nom: rec.nom, prenom: rec.prenom, co: rec.co, st: rec.st, dp: rec.dp ?? '', dt: rec.dt ?? '', recip: rec.recip ?? '' })
  let f = $state(init()), ask = $state(false)
  async function ok() { if ((await act('record_save', $state.snapshot(f), 'Fiche enregistrée')) !== undefined) onclose() }
  async function del() { if ((await act('record_delete', { id: rec.id }, 'Fiche supprimée')) !== undefined) onclose() }
</script>

{#if ask}
  <Sheet title="Supprimer cette fiche ?" onclose={() => (ask = false)}>
    <p><b>{rec.nom} {rec.prenom}</b> ({rec.nc || 'sans numéro'}) sera supprimé, aussi sur les appareils connectés. Cette action est définitive.</p>
    {#snippet actions()}<button class="btn" onclick={() => (ask = false)}>Annuler</button><button class="btn bad" onclick={del}>Supprimer</button>{/snippet}
  </Sheet>
{:else}
  <Sheet title="Fiche de l'assuré" {onclose}>
    <label class="field"><span>N° CAMU</span><input class="in num" bind:value={f.nc} /></label>
    <div class="two">
      <label class="field"><span>Nom</span><input class="in" bind:value={f.nom} /></label>
      <label class="field"><span>Prénom</span><input class="in" bind:value={f.prenom} /></label>
    </div>
    <label class="field"><span>Entreprise</span><input class="in" bind:value={f.co} /></label>
    <div class="two">
      <label class="field"><span>Statut</span><select class="in" bind:value={f.st}>{#each Object.entries(ST) as [v, [l]] (v)}<option value={v}>{l}</option>{/each}</select></label>
      <label class="field"><span>Date de production</span><input class="in" type="date" bind:value={f.dp} /></label>
      <label class="field"><span>Date de transmission</span><input class="in" type="date" bind:value={f.dt} /></label>
      <label class="field"><span>Réceptionnaire</span><input class="in" bind:value={f.recip} /></label>
    </div>
    {#if rec.motif}<p class="sub">Rejet : {[rec.motif, rec.action, rec.obs].filter(Boolean).join(' · ')}</p>{/if}
    {#snippet actions()}<button class="btn quiet" style="color:var(--red);margin-right:auto" onclick={() => (ask = true)}>Supprimer</button><button class="btn pri" onclick={ok}>Enregistrer</button>{/snippet}
  </Sheet>
{/if}
