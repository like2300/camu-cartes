<script lang="ts">
  import { call, pick, SHEETS, nn, plural } from './api'
  import { act, app, toast, go } from './state.svelte'
  import Sheet from './Sheet.svelte'
  import Icon from './Icon.svelte'
  let p = $state<any>(null), co = $state(''), keep = $state<number[]>([]), busy = $state(false)
  const close = () => (app.importing = false)
  async function choose() {
    try {
      const f = await pick(SHEETS)
      if (!f) return
      busy = true
      p = await call('import_preview', { ...f })
      co = p.co
      keep = p.dups.map((d: any) => d.i)
    } catch (e) { toast(e, true) }
    busy = false
  }
  async function confirm() {
    busy = true
    const r = await act('import_confirm', { co, dups: $state.snapshot(keep) }, (r) => `${r.co} : ${plural(r.added, 'nouveau', 'nouveaux')}, ${plural(r.dups, 'doublon')}`)
    busy = false
    if (r) { close(); go('prod') }
  }
</script>

<Sheet title={p ? 'Vérifier le lot' : 'Importer un lot'} onclose={close} wide={!!p} actions={p ? foot : undefined}>
  {#if !p}
    <button class="drop" onclick={choose} disabled={busy}>
      <Icon name="up" size={36} /><b>{busy ? 'Lecture du fichier…' : 'Choisir un fichier Excel ou CSV'}</b>
      <span class="sub">Colonnes : Numéro CAMU, Nom, Prénom.<br />Le nom du fichier devient le nom de l'entreprise.</span>
    </button>
  {:else}
    <label class="field"><span>Entreprise</span><input class="in" bind:value={co} /></label>
    <div class="sum"><div class="card"><strong class="num">{nn(p.total)}</strong><span class="sub">lignes</span></div><div class="card green"><strong class="num">{nn(p.fresh)}</strong><span class="sub">nouveaux</span></div><div class="card violet"><strong class="num">{nn(p.dups.length)}</strong><span class="sub">doublons</span></div></div>
    {#if p.dups.length}
      <h3>Doublons trouvés</h3>
      <p class="sub">Décochez ceux à produire quand même.</p>
      <div class="list card">{#each p.dups as d (d.i)}<label><input type="checkbox" value={d.i} bind:group={keep} /><span><b>{d.nom} {d.prenom}</b><span class="sub">{d.nc} · {d.why}</span></span></label>{/each}</div>
    {/if}
    {#if p.sample.length}
      <h3>Nouveaux</h3>
      <div class="list card">{#each p.sample as d (d.i)}<div><span><b>{d.nom} {d.prenom}</b><span class="sub">{d.nc || 'Sans numéro'}</span></span></div>{/each}{#if p.fresh > p.sample.length}<div class="sub">et {nn(p.fresh - p.sample.length)} autres</div>{/if}</div>
    {/if}
  {/if}
</Sheet>
{#snippet foot()}<button class="btn" onclick={close}>Annuler</button><button class="btn pri" onclick={confirm} disabled={busy || !co.trim()}>{busy ? 'Import en cours…' : `Importer ${plural(p.total, 'assuré')}`}</button>{/snippet}

<style>
  .drop { width: 100%; display: grid; justify-items: center; gap: 8px; padding: 40px 20px; border: 1.5px dashed var(--line2); border-radius: 12px; transition: .15s; color: var(--acc-text) }
  .drop:hover { background: var(--acc-soft); border-color: var(--acc) }
  .drop b { font-size: 16px; font-weight: 600 }
  .sum { display: grid; grid-template-columns: repeat(3, 1fr); gap: 10px }
  .sum .card { padding: 12px 16px; display: grid }
  .sum strong { font-size: 24px; font-weight: 600; color: var(--c) }
  h3 { margin: 18px 0 4px }
  .list { max-height: 210px; overflow: auto; padding: 4px; margin-top: 6px }
  .list label, .list div { display: flex; gap: 12px; align-items: center; padding: 7px 10px }
  .list span span { display: block; font-size: 13px } .list b { font-weight: 500 }
</style>
