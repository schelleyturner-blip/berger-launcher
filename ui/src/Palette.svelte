<script>
  // Ctrl K: jump to a pack or screen, add mods, or start an upgrade.
  let { packs, screens, onpick, onclose } = $props()
  let q = $state('')
  let sel = $state(0)
  let box

  const groups = $derived([
    ['Packs', packs.map((p) => ({ label: p.name, hint: 'Open pack', run: () => onpick({ screen: 'pack', pack: p }) }))],
    ['Mods', packs.map((p) => ({ label: 'Add mods to ' + p.name, hint: 'Browse', run: () => onpick({ screen: 'browse', pack: p }) }))],
    ['Upgrades', packs.map((p) => ({ label: 'Upgrade ' + p.name, hint: 'Upgrade Center', run: () => onpick({ screen: 'upgrade', pack: p }) }))],
    ['Actions', screens.map(([k, t]) => ({ label: t, hint: 'Go to', run: () => onpick({ screen: k }) }))]
  ])
  // Each group shows a few entries, more once you start typing.
  const shown = $derived(
    groups
      .map(([name, list]) => [name, list.filter((a) => a.label.toLowerCase().includes(q.trim().toLowerCase())).slice(0, q.trim() ? 6 : 4)])
      .filter(([, list]) => list.length)
  )
  const flat = $derived(shown.flatMap(([, l]) => l))
  $effect(() => { q; sel = 0 })
  $effect(() => box?.focus())

  function key(e) {
    if (e.key === 'Escape') onclose()
    else if (e.key === 'ArrowDown') { sel = Math.min(sel + 1, flat.length - 1); e.preventDefault() }
    else if (e.key === 'ArrowUp') { sel = Math.max(sel - 1, 0); e.preventDefault() }
    else if (e.key === 'Enter' && flat[sel]) { flat[sel].run(); onclose() }
    else if (e.key === 'Tab') { e.preventDefault(); box?.focus() } // the box is the only stop, so focus stays inside
  }
</script>

<div class="scrim back" role="presentation" onclick={onclose}>
  <div class="pal modal" role="dialog" aria-modal="true" aria-label="Command palette" tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={key}>
    <input bind:this={box} class="q" placeholder="Jump to a pack, add mods, start an upgrade" aria-label="Search commands" bind:value={q} />
    <div class="list">
      {#each shown as [name, list]}
        <div class="kicker g">{name}</div>
        {#each list as f}
          {@const i = flat.indexOf(f)}
          <button class="opt" class:on={i === sel} onmouseenter={() => (sel = i)} onclick={() => { f.run(); onclose() }}>
            <span>{f.label}</span><span class="meta">{f.hint}</span>
          </button>
        {/each}
      {:else}<div class="meta" style="padding:12px">Nothing matches.</div>{/each}
    </div>
  </div>
</div>

<style>
  .back{display:flex;justify-content:center;align-items:flex-start;padding-top:12vh;z-index:100}
  .pal{width:560px;max-width:92vw;max-height:70vh;display:flex;flex-direction:column;overflow:hidden;animation:in var(--t-dialog) var(--ease)}
  @keyframes in{from{opacity:0;transform:translateY(-4px)}to{opacity:1;transform:none}}
  .q{height:44px;padding:0 16px;border:0;border-bottom:1px solid var(--line);background:transparent;font-size:15px;outline-offset:-2px}
  .list{overflow-y:auto;padding:4px 8px 8px}
  .g{padding:12px 8px 4px}
  .opt{display:flex;justify-content:space-between;align-items:center;width:100%;height:32px;padding:0 8px;border:0;border-radius:var(--r-ctl);background:none;text-align:left}
  .opt.on{background:var(--bg-selected)}
</style>
