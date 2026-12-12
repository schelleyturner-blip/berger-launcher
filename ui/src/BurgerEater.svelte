<script>
  // A pixel guy with an oversized mouth eats a pixel burger. Each step of progress is one bite, the same size every time.
  // When it is done he eats whatever is left and ends up full. Reach for `progress` (0 to 1) and `done`.
  let { progress = 0, done = false, scale = 5, label = 'Eating the burger' } = $props()

  const BITES = 4
  const EDGE = [0, 5, 10, 14, 24] // how far the bites reach, in burger pixels. Four big chunks.
  const BX = 17 // where the burger starts
  const BY = 6 // the burger sits level with the middle of the mouth

  const burgerRows = [
    [4, 2, 8, '#d98a2b'], [2, 3, 12, '#d98a2b'], [1, 4, 14, '#d98a2b'], [1, 5, 14, '#d98a2b'], [2, 6, 12, '#d98a2b'],
    [1, 7, 14, '#5eb84a'], [2, 8, 12, '#f6d23a'], [1, 9, 14, '#6b3a22'], [1, 10, 14, '#6b3a22'],
    [2, 11, 12, '#c87a24'], [2, 12, 12, '#c87a24'], [3, 13, 10, '#c87a24']
  ]
  const px = []
  for (const [x, y, w, c] of burgerRows) for (let i = 0; i < w; i++) px.push([x + i, y, c])
  px.push([5, 4, '#f2c14e'], [10, 5, '#f2c14e'])

  const C = { h: '#4a2f1d', s: '#f0c08a', e: '#1a1a1a', m: '#3b1418', t: '#d9534f', w: '#ffffff', b: '#4a7bd0' }
  const open = ['....hhhhhhh....', '...hhhhhhhhh...', '..hhhhhhhhhhh..', '..hhhsssssshh..', '..hhsssssssss..', '..hssssssesss..', '..hsssssssssss.', '..hssssswwwwwww', '..hssssmmmmmmmm', '..hssssmmmmmmmm', '..hssssmmmmmmmm', '..hssssmmmmmmmm', '..hssssmmmmmmmm', '..hssssmmmmmmmm', '..hssssmmmmmmmm', '..hssssmmmmmmmm', '..hssssmmmmmmmm', '..hssssmttttmmm', '..hssssmttttmmm', '..hssssmttttmmm', '..hssssmmmmmmmm', '..hssssswwwwwww', '..hsssssssssss.', '...ssssssss....', '....bbbbbbb....', '...bbbbbbbbb...', '...bbbbbbbbb...', '...bbbbbbbbb...']
  const shut = ['....hhhhhhh....', '...hhhhhhhhh...', '..hhhhhhhhhhh..', '..hhhsssssshh..', '..hhsssssssss..', '..hssssssesss..', '..hsssssssssss.', '..hsssssssssss.', '..hsssssssssss.', '..hsssssssssss.', '..hsssssssssss.', '..hsssssssssss.', '..hsssssssssss.', '..hssssmmmmmmmm', '..hssssmmmmmmmm', '..hssssmmmmmmmm', '..hsssssssssss.', '..hsssssssssss.', '..hsssssssssss.', '..hsssssssssss.', '..hsssssssssss.', '..hsssssssssss.', '..hsssssssssss.', '...ssssssss....', '....bbbbbbb....', '...bbbbbbbbb...', '...bbbbbbbbb...', '...bbbbbbbbb...']
  const cells = (rows) => rows.flatMap((r, y) => [...r].map((ch, x) => (ch in C ? [x, y, C[ch]] : null)).filter(Boolean))
  const openCells = cells(open)
  const shutCells = cells(shut)

  // Progress only goes forward. A download with several stages starts over at zero each time, and the burger must not grow back.
  let peak = $state(0)
  $effect(() => { if (progress > peak) peak = Math.min(1, progress) })
  const target = $derived(done ? BITES : Math.min(BITES - 1, Math.floor(peak * BITES)))
  let shown = $state(0)
  $effect(() => {
    if (shown === target) return
    // Going down means a new run, so reset. Going up takes one bite at a time, quicker when he is finishing.
    if (target < shown) { shown = target; return }
    const t = setTimeout(() => (shown += 1), done ? 170 : 60)
    return () => clearTimeout(t)
  })
  const edge = $derived(EDGE[shown])
  const left = $derived(px.filter(([x, y]) => x + Math.floor(Math.abs(y - 7.5) * 0.55) >= edge))
  const full = $derived(done && shown >= BITES)
</script>

<svg class="eater" class:full width={33 * scale} height={28 * scale} viewBox="0 0 33 28" shape-rendering="crispEdges" role="img" aria-label={label}>
  <g class="guy" style="transform:translateX({Math.min(edge, 16)}px)">
    <g class="shut">{#each shutCells as [x, y, c]}<rect {x} {y} width="1" height="1" fill={c} />{/each}</g>
    {#if !full}<g class="open">{#each openCells as [x, y, c]}<rect {x} {y} width="1" height="1" fill={c} />{/each}</g>{/if}
    {#if full}<rect x="8" y="6" width="2" height="1" fill="#e58a8a" /><rect x="11" y="6" width="2" height="1" fill="#e58a8a" />{/if}
  </g>
  <g transform="translate({BX} {BY})">{#each left as [x, y, c]}<rect {x} {y} width="1" height="1" fill={c} />{/each}</g>
</svg>

<style>
  .eater{display:block;image-rendering:pixelated}
  .guy{transition:transform 240ms steps(3,end)}
  .open{animation:chomp 560ms steps(1) infinite}
  @keyframes chomp{0%{visibility:visible}50%{visibility:hidden}}
  :global([data-motion='off']) .open{display:none}
  @media (prefers-reduced-motion:reduce){.open{display:none}}
</style>
