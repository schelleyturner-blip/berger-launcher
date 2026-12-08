<script>
  import { call, fmtDate } from './lib.js'
  import { say } from './store.svelte.js'

  let shots = $state([])
  let urls = $state({})
  let big = $state(null)
  let armed = $state('')

  async function load() {
    shots = (await call('list_screenshots', { id: null }).catch(() => [])) ?? []
  }
  load()
  // Thumbnails load as they scroll into view, one at a time.
  function lazy(node, s) {
    const key = s.pack + '/' + s.name
    const io = new IntersectionObserver(async ([e]) => {
      if (!e.isIntersecting) return
      io.disconnect()
      try { urls[key] = await call('screenshot_data', { id: s.pack, name: s.name }) } catch {}
    })
    io.observe(node)
    return { destroy: () => io.disconnect() }
  }
  async function del(s) {
    const k = s.pack + s.name
    if (armed !== k) { armed = k; setTimeout(() => (armed = ''), 3000); return }
    armed = ''
    try { await call('delete_screenshot', { id: s.pack, name: s.name }); big = null; await load() } catch (e) { say(String(e), true) }
  }
</script>

<section class="page">
  <h1>Screenshots</h1>
  {#if shots.length === 0}
    <div class="card empty">No screenshots yet. Press F2 in the game and they show up here.</div>
  {:else}
    <div class="grid">
      {#each shots as s (s.pack + s.name)}
        <button class="shot" use:lazy={s} onclick={() => (big = s)} aria-label="Open {s.name}">
          {#if urls[s.pack + '/' + s.name]}<img src={urls[s.pack + '/' + s.name]} alt={s.name} />{:else}<div class="ph"></div>{/if}
          <span class="muted cap">{s.pack} · {fmtDate(s.modified)}</span>
        </button>
      {/each}
    </div>
  {/if}
</section>

{#if big}
  <div class="lb" role="dialog" aria-label="Screenshot">
    <img src={urls[big.pack + '/' + big.name]} alt={big.name} />
    <div style="display:flex;gap:8px">
      <button class="btn" onclick={() => (big = null)}>Close</button>
      <button class="btn" class:bad={armed === big.pack + big.name} onclick={() => del(big)}>{armed === big.pack + big.name ? 'Sure?' : 'Delete'}</button>
    </div>
  </div>
{/if}

<style>
  .empty{padding:28px;text-align:center;color:var(--mute)}
  .grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(220px,1fr));gap:12px}
  .shot{background:none;border:0;padding:0;text-align:left;display:flex;flex-direction:column;gap:6px}
  .shot img,.ph{width:100%;aspect-ratio:16/9;object-fit:cover;border-radius:6px;border:1px solid var(--line);background:var(--card)}
  .cap{font-size:12px}
  .lb{position:fixed;inset:0;background:var(--scrim);z-index:60;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:14px;padding:30px}
  .lb img{max-width:100%;max-height:calc(100% - 60px);border-radius:6px}
  .btn.bad{border-color:var(--bad);color:var(--bad)}
</style>
