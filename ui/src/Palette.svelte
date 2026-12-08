<script>
  // Ctrl K: type to jump to a pack or a screen, or start a pack.
  let { packs, screens, onpick, onclose } = $props()
  let q = $state('')
  let sel = $state(0)
  let box

  const all = $derived([
    ...screens.map(([k, t]) => ({ label: t, hint: 'Go to', run: () => onpick({ screen: k }) })),
    ...packs.flatMap((p) => [
      { label: p.name, hint: 'Open pack', run: () => onpick({ screen: 'pack', pack: p }) },
      { label: 'Add to ' + p.name, hint: 'Browse mods', run: () => onpick({ screen: 'browse', pack: p }) }
    ])
  ])
  const found = $derived(all.filter((a) => a.label.toLowerCase().includes(q.trim().toLowerCase())).slice(0, 8))
  $effect(() => { q; sel = 0 })
  $effect(() => box?.focus())

  function key(e) {
    if (e.key === 'Escape') onclose()
    else if (e.key === 'ArrowDown') { sel = Math.min(sel + 1, found.length - 1); e.preventDefault() }
    else if (e.key === 'ArrowUp') { sel = Math.max(sel - 1, 0); e.preventDefault() }
    else if (e.key === 'Enter' && found[sel]) { found[sel].run(); onclose() }
  }
</script>

<div class="back" role="presentation" onclick={onclose}>
  <div class="pal card" role="dialog" aria-label="Command palette" tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={key}>
    <input bind:this={box} class="in" placeholder="Jump to a pack or screen" aria-label="Search" bind:value={q} />
    {#each found as f, i}
      <button class="opt" class:on={i === sel} onmouseenter={() => (sel = i)} onclick={() => { f.run(); onclose() }}>
        <span>{f.label}</span><span class="muted">{f.hint}</span>
      </button>
    {:else}<div class="muted" style="padding:10px">Nothing matches.</div>{/each}
  </div>
</div>

<style>
  .back{position:fixed;inset:0;background:rgba(0,0,0,.5);z-index:70;display:flex;justify-content:center;padding-top:14vh}
  .pal{width:480px;max-width:90vw;height:fit-content;padding:8px;display:flex;flex-direction:column;gap:4px;background:#131315}
  .opt{display:flex;justify-content:space-between;padding:8px 10px;border:0;border-radius:6px;background:none;text-align:left}
  .opt.on{background:#1e1e21}
</style>
