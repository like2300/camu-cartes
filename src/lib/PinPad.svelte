<script lang="ts">
  let { onpin, error = '', busy = false }: { onpin: (pin: string) => Promise<unknown> | void; error?: string; busy?: boolean } = $props()
  import Icon from './Icon.svelte'
  let v = $state('')
  let shake = $state(false)
  $effect(() => { if (error) { shake = true; v = ''; setTimeout(() => (shake = false), 420) } })
  async function push(d: string) {
    if (busy || v.length >= 6) return
    v += d
    if (v.length === 6) { const p = v; await new Promise((r) => setTimeout(r, 120)); await onpin(p); v = '' }
  }
  const pop = () => (v = v.slice(0, -1))
  function key(e: KeyboardEvent) {
    if ((e.target as HTMLElement).tagName === 'INPUT') return
    if (/^\d$/.test(e.key)) push(e.key)
    else if (e.key === 'Backspace') pop()
  }
</script>

<svelte:window onkeydown={key} />
<div class="pin">
  <div class="dots" class:shake class:busy role="status" aria-label="{v.length} chiffres sur 6">
    {#each Array(6) as _, i}<i class:on={i < v.length}></i>{/each}
  </div>
  <p class="err" role="alert">{error}</p>
  <div class="pad">
    {#each ['1', '2', '3', '4', '5', '6', '7', '8', '9'] as d}<button onclick={() => push(d)}>{d}</button>{/each}
    <span></span>
    <button onclick={() => push('0')}>0</button>
    <button class="plain" onclick={pop} aria-label="Effacer le dernier chiffre"><Icon name="bksp" size={24} /></button>
  </div>
</div>

<style>
  .pin { display: grid; justify-items: center }
  .dots { display: flex; gap: 16px; padding: 8px }
  i { width: 13px; height: 13px; border-radius: 50%; border: 1.5px solid var(--line2); transition: .15s var(--ease) }
  i.on { background: var(--acc); border-color: var(--acc); scale: 1.15 }
  .busy i { animation: wait .8s infinite alternate }
  @keyframes wait { to { opacity: .3 } }
  .shake { animation: shake .4s }
  @keyframes shake { 20%, 60% { translate: -9px } 40%, 80% { translate: 9px } }
  .err { min-height: 22px; margin: 6px 0 12px; color: var(--red); text-align: center }
  .pad { display: grid; grid-template-columns: repeat(3, 72px); gap: 12px 18px }
  .pad button { height: 60px; border-radius: 30px; font-size: 24px; background: var(--card); border: 1px solid var(--line); display: grid; place-items: center; transition: .12s }
  .pad button:hover { background: var(--hover) }
  .pad button:active { background: var(--acc-soft); scale: .94 }
  .pad .plain { background: none; border-color: transparent }
</style>
