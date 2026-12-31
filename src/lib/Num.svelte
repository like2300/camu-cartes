<script lang="ts">
  import { Tween, prefersReducedMotion } from 'svelte/motion'
  import { cubicOut } from 'svelte/easing'
  import { nn } from './api'
  let { value }: { value: number } = $props()
  const t = new Tween(0, { duration: prefersReducedMotion.current ? 0 : 700, easing: cubicOut })
  $effect(() => { t.target = value })
</script>
<span class="num">{nn(t.current)}</span>
