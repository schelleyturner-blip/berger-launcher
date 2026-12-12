<script>
  // A small picture for a mod, resource pack or shader. When there is none, or it does not load (offline), a coloured letter tile stands in.
  let { src = null, name = '', size = 24, radius = 5 } = $props()
  let failed = $state(false)
  $effect(() => { src; failed = false })
  const hue = $derived([...(name || '?')].reduce((a, c) => (a * 31 + c.charCodeAt(0)) % 360, 7))
</script>

{#if src && !failed}
  <img {src} alt="" width={size} height={size} loading="lazy" decoding="async" onerror={() => (failed = true)} style="width:{size}px;height:{size}px;border-radius:{radius}px" />
{:else}
  <span class="ph mono" aria-hidden="true" style="width:{size}px;height:{size}px;border-radius:{radius}px;font-size:{Math.round(size * 0.5)}px;background:linear-gradient(135deg,hsl({hue} 22% 34%),hsl({(hue + 50) % 360} 20% 22%))">{(name || '?')[0]}</span>
{/if}

<style>
  img{display:block;object-fit:cover;background:var(--bg-raised);flex-shrink:0}
  .ph{display:flex;align-items:center;justify-content:center;color:rgb(244 242 237 / .75);text-transform:uppercase;flex-shrink:0}
</style>
