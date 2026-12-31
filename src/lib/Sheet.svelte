<script lang="ts">
  import type { Snippet } from 'svelte'
  import { fade, fly, scale } from 'svelte/transition'
  import { cubicOut } from 'svelte/easing'
  import { app, layers } from './state.svelte'
  import Icon from './Icon.svelte'
  let { title, onclose, children, actions, wide = false }: { title: string; onclose: () => void; children: Snippet; actions?: Snippet; wide?: boolean } = $props()

  let el: HTMLElement
  $effect(() => {
    const close = () => onclose()
    const before = document.activeElement as HTMLElement | null
    layers.push(close)
    el.focus()
    return () => { layers.splice(layers.indexOf(close), 1); before?.focus?.() }
  })
  function key(e: KeyboardEvent) {
    if (e.key === 'Escape') { e.stopPropagation(); onclose() }
    if (e.key !== 'Tab') return
    const f = [...el.querySelectorAll<HTMLElement>('button,input,select,textarea')].filter((x) => !x.hasAttribute('disabled') && x.offsetParent)
    const [a, z] = [f[0], f.at(-1)]
    if (e.shiftKey && (document.activeElement === a || document.activeElement === el)) { e.preventDefault(); z?.focus() }
    else if (!e.shiftKey && document.activeElement === z) { e.preventDefault(); a?.focus() }
  }
  // Mobile : glisser la poignée vers le bas ferme le panneau.
  let y0 = 0, dy = $state(0), drag = $state(false)
  const down = (e: PointerEvent) => { if (!app.small) return; drag = true; y0 = e.clientY; (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId) }
  const move = (e: PointerEvent) => { if (drag) dy = Math.max(0, e.clientY - y0) }
  const up = () => { drag = false; if (dy > 110) onclose(); else dy = 0 }
  const enter = (n: Element) => (app.small ? fly(n, { y: 500, duration: 320, easing: cubicOut, opacity: 1 }) : scale(n, { start: 0.96, duration: 180, easing: cubicOut }))
</script>

<div class="veil" transition:fade={{ duration: 160 }} onclick={onclose} aria-hidden="true"></div>
<div class="holder">
  <div class="sheet" class:wide class:drag bind:this={el} role="dialog" aria-modal="true" aria-label={title} tabindex="-1" onkeydown={key} transition:enter style:translate="0 {dy}px">
    <header onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up}>
      <span class="grip"></span>
      <h2>{title}</h2>
      <button class="icon" onclick={onclose} onpointerdown={(e) => e.stopPropagation()} aria-label="Fermer"><Icon name="x" /></button>
    </header>
    <div class="body">{@render children()}</div>
    {#if actions}<footer>{@render actions()}</footer>{/if}
  </div>
</div>

<style>
  .veil { position: fixed; inset: 0; background: #0006; z-index: 40 }
  .holder { position: fixed; inset: 0; z-index: 41; display: grid; place-items: center; pointer-events: none; padding: 24px }
  .sheet { pointer-events: auto; width: min(480px, 100%); max-height: 100%; display: flex; flex-direction: column; background: var(--solid); border: 1px solid var(--line); border-radius: 12px; box-shadow: var(--deep); outline: 0; overflow: hidden }
  .sheet.wide { width: min(760px, 100%) }
  header { display: flex; align-items: center; padding: 18px 14px 6px 24px }
  h2 { flex: 1; font-size: 20px; font-weight: 600; text-wrap: balance }
  .body { padding: 10px 24px 22px; overflow: auto; overscroll-behavior: contain }
  footer { display: flex; justify-content: flex-end; gap: 8px; padding: 16px 24px; background: var(--bg); border-top: 1px solid var(--line) }
  .grip { display: none }
  @media (max-width: 760px) {
    .holder { padding: 0; place-items: end stretch }
    .sheet, .sheet.wide { width: 100%; max-height: calc(100% - 40px - env(safe-area-inset-top)); border-radius: 20px 20px 0 0; border-width: 1px 0 0; transition: translate .25s cubic-bezier(.1,.9,.2,1) }
    .sheet.drag { transition: none }
    header { position: relative; padding: 24px 12px 8px 20px; touch-action: none }
    .grip { display: block; position: absolute; top: 8px; left: 50%; width: 36px; height: 4px; margin-left: -18px; border-radius: 2px; background: var(--line2) }
    .body { padding: 8px 20px 20px }
    footer { padding: 12px 20px calc(12px + env(safe-area-inset-bottom)) }
    footer :global(.btn) { flex: 1 }
  }
</style>
