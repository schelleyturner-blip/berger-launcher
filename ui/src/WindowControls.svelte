<script>
  // Minimize, maximize and close, now that the system title bar is gone. They sit at the far right of the top bar.
  import { onMount } from 'svelte'
  const tauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
  let win = null
  let maxed = $state(false)

  onMount(async () => {
    if (!tauri) return
    const { getCurrentWindow } = await import('@tauri-apps/api/window')
    win = getCurrentWindow()
    const sync = async () => { try { maxed = await win.isMaximized() } catch {} }
    sync()
    const off = await win.onResized(sync)
    return () => off()
  })
  const run = (f) => () => { try { win?.[f]() } catch {} }
</script>

{#if tauri}
  <div class="wc" role="group" aria-label="Window">
    <button class="w" aria-label="Minimize" onclick={run('minimize')}>
      <svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.2" aria-hidden="true"><path d="M2 6h8" /></svg>
    </button>
    <button class="w" aria-label={maxed ? 'Restore' : 'Maximize'} onclick={run('toggleMaximize')}>
      {#if maxed}
        <svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.2" aria-hidden="true"><rect x="2" y="3.5" width="6.5" height="6.5" /><path d="M4 3.5V2h6v6H8.5" /></svg>
      {:else}
        <svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.2" aria-hidden="true"><rect x="2" y="2" width="8" height="8" /></svg>
      {/if}
    </button>
    <button class="w x" aria-label="Close" onclick={run('close')}>
      <svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.2" aria-hidden="true"><path d="M2.5 2.5l7 7M9.5 2.5l-7 7" /></svg>
    </button>
  </div>
{/if}

<style>
  .wc{display:flex;align-items:center;gap:2px;margin-left:8px;padding-left:10px;border-left:1px solid var(--line)}
  .w{display:inline-flex;align-items:center;justify-content:center;width:32px;height:28px;padding:0;background:none;border:0;border-radius:var(--r-ctl);color:var(--text-2);transition:background-color var(--t-hover) var(--ease),color var(--t-hover) var(--ease)}
  .w:hover{background:var(--bg-hover);color:var(--text-1)}
  .w.x:hover{background:var(--bad);color:#fff}
</style>
