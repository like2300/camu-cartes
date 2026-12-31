<script lang="ts">
  let { label, options, value = $bindable('') }: { label: string; options: string[]; value?: string } = $props()
  let sel = $state(''), other = $state('')
  $effect(() => { value = sel === 'Autre' ? other.trim() || 'Autre' : sel })
</script>
<label class="field"><span>{label}</span>
  <select class="in" bind:value={sel}><option value="">Choisir</option>{#each options as o}<option>{o}</option>{/each}<option>Autre</option></select>
</label>
{#if sel === 'Autre'}<label class="field"><span>Préciser</span><input class="in" bind:value={other} /></label>{/if}
