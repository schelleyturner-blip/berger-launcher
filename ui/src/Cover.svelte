<script>
  import { covers, loadCover } from './store.svelte.js'
  // A pack's cover picture, or a color made from its name when it has none.
  let { pack, height = 96, radius = 6 } = $props()
  $effect(() => { loadCover(pack) })
  const hue = $derived([...pack.name].reduce((a, c) => (a * 31 + c.charCodeAt(0)) % 360, 7))
  const url = $derived(pack.cover ? covers[pack.id] : null)
</script>

<div class="cv" style="height:{height}px;border-radius:{radius}px;{url ? `background-image:url("${url}")` : `background-image:linear-gradient(135deg,hsl(${hue} 40% 24%),hsl(${(hue + 50) % 360} 38% 12%))`}" role="img" aria-label="Cover of {pack.name}">
  {#if !url}<span class="mono">{pack.name[0]}</span>{/if}
</div>

<style>
  .cv{width:100%;background-size:cover;background-position:center;display:flex;align-items:center;justify-content:center;border:1px solid var(--line);overflow:hidden}
  span{font-size:30px;color:rgba(255,255,255,.55);text-transform:uppercase}
</style>
