<script>
  import { covers, loadCover } from './store.svelte.js'
  // A pack's small picture: its cover if it has one, otherwise a coloured letter tile. `status` adds a tiny dot in the corner (ok, warn, bad).
  let { pack, size = 20, status = '' } = $props()
  $effect(() => { loadCover(pack) })
  const hue = $derived([...pack.name].reduce((a, c) => (a * 31 + c.charCodeAt(0)) % 360, 7))
  const url = $derived(pack.cover ? covers[pack.id] : null)
</script>

<span class="pi" style="width:{size}px;height:{size}px" role="img" aria-label={pack.name}>
  <span class="face mono" style="font-size:{Math.round(size * 0.5)}px;{url ? `background-image:url('${url}')` : `background-image:linear-gradient(135deg,hsl(${hue} 22% 34%),hsl(${(hue + 50) % 360} 20% 22%))`}">{#if !url}{pack.name[0]}{/if}</span>
  {#if status}<i class="sd {status}"></i>{/if}
</span>

<style>
  .pi{position:relative;display:inline-block;flex-shrink:0}
  .face{display:flex;align-items:center;justify-content:center;width:100%;height:100%;border-radius:5px;background-size:cover;background-position:center;color:rgb(244 242 237 / .75);text-transform:uppercase}
  .sd{position:absolute;right:-3px;bottom:-3px;width:8px;height:8px;border-radius:50%;background:var(--line-strong);box-shadow:0 0 0 2px var(--bg-sidebar, var(--bg-raised))}
  .sd.ok{background:var(--ok)}.sd.warn{background:var(--warn)}.sd.bad{background:var(--bad)}.sd.info{background:var(--info)}
</style>
