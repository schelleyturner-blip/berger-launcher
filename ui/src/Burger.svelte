<script>
  let { size = 20 } = $props()
  // 16x16 pixel burger. One rect per row run keeps it tiny.
  const rows = [
    [4, 2, 8, '#d98a2b'], [2, 3, 12, '#d98a2b'], [1, 4, 14, '#d98a2b'], [1, 5, 14, '#d98a2b'], [2, 6, 12, '#d98a2b'],
    [1, 7, 14, '#5eb84a'], [2, 8, 12, '#f6d23a'], [1, 9, 14, '#6b3a22'], [1, 10, 14, '#6b3a22'],
    [2, 11, 12, '#c87a24'], [2, 12, 12, '#c87a24'], [3, 13, 10, '#c87a24']
  ]
</script>

<svg width={size} height={size} viewBox="0 0 16 16" shape-rendering="crispEdges" aria-hidden="true">
  {#each rows as [x, y, w, fill]}<rect {x} {y} width={w} height="1" {fill} />{/each}
  <rect x="5" y="4" width="1" height="1" fill="#f2c14e" /><rect x="10" y="5" width="1" height="1" fill="#f2c14e" />
</svg>
