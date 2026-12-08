<script>
  // A small dialog that says exactly what will happen before it happens. Focus stays inside it, Escape cancels,
  // and focus goes back to whatever opened it.
  let { title, confirmLabel, danger = false, busy = false, oncancel, onconfirm, children } = $props()
  let box = $state()
  const opener = typeof document !== 'undefined' ? document.activeElement : null
  $effect(() => { box?.querySelector('[data-first]')?.focus() })
  $effect(() => () => opener?.focus?.())

  function key(e) {
    if (e.key === 'Escape') { e.stopPropagation(); oncancel() }
    if (e.key !== 'Tab') return
    const f = [...box.querySelectorAll('button:not(:disabled),input:not(:disabled),select,[tabindex="0"]')]
    if (!f.length) return
    const [a, z] = [f[0], f[f.length - 1]]
    if (e.shiftKey && document.activeElement === a) { e.preventDefault(); z.focus() }
    else if (!e.shiftKey && document.activeElement === z) { e.preventDefault(); a.focus() }
  }
</script>

<div class="scrim back" role="presentation" onclick={oncancel}>
  <div class="cf modal" role="alertdialog" aria-modal="true" aria-labelledby="cf-t" tabindex="-1" bind:this={box} onclick={(e) => e.stopPropagation()} onkeydown={key}>
    <h2 id="cf-t">{title}</h2>
    <div class="body">{@render children?.()}</div>
    <div class="foot">
      <button class="btn" data-first onclick={oncancel}>Cancel</button>
      <button class="btn" class:primary={!danger} class:bad={danger} disabled={busy} onclick={onconfirm}>{confirmLabel}</button>
    </div>
  </div>
</div>

<style>
  .back{display:grid;place-items:center}
  .cf{width:min(480px,calc(100vw - 48px));padding:20px 24px;display:flex;flex-direction:column;gap:12px}
  h2{margin:0;font-size:16px;font-weight:500;line-height:24px}
  .body{display:flex;flex-direction:column;gap:8px;font-size:13px;color:var(--text-2)}
  .foot{display:flex;justify-content:flex-end;gap:8px;margin-top:4px}
</style>
