<script>
  import { call } from './lib.js'

  let query = $state('')
  let hits = $state([])
  let busy = $state(false)
  let error = $state('')
  let timer

  // Search 300ms after the person stops typing, so Modrinth is not hit on every key.
  function typed() {
    clearTimeout(timer)
    timer = setTimeout(search, 300)
  }
  async function search() {
    busy = true
    try { hits = await call('search_mods', { query }); error = '' } catch (e) { error = String(e) }
    busy = false
  }
  const fmt = (n) => (n >= 1e6 ? (n / 1e6).toFixed(1) + 'M' : n >= 1e3 ? Math.round(n / 1e3) + 'k' : n)
  search()
</script>

<section class="page">
  <h1>Browse</h1>
  <input class="card search" aria-label="Search mods" placeholder="Search Modrinth mods" bind:value={query} oninput={typed} />
  {#if error}<div class="err">{error}</div>{/if}
  <div style="display:flex;flex-direction:column;gap:8px">
    {#each hits as h (h.project_id)}
      <div class="card row">
        {#if h.icon_url}<img src={h.icon_url} alt="" width="44" height="44" />{:else}<div class="ph mono">{h.title[0]}</div>{/if}
        <div style="flex:1;min-width:0">
          <div><b style="font-size:15px">{h.title}</b> <span class="muted" style="font-size:12px;margin-left:6px">by {h.author}</span></div>
          <div style="margin-top:3px;color:#a1a1a6;font-size:13px">{h.description}</div>
        </div>
        <span class="muted" style="font-size:12px">{fmt(h.downloads)} downloads</span>
        <button class="btn accent" disabled title="Installing arrives next">Install</button>
      </div>
    {/each}
    {#if !busy && hits.length === 0}<div class="muted">No results. Try another word.</div>{/if}
  </div>
</section>

<style>
  .search{padding:10px 14px;color:var(--text);cursor:text}
  .row{display:flex;align-items:center;gap:14px;padding:12px 14px}
  img,.ph{width:44px;height:44px;border-radius:6px;border:1px solid var(--line2);object-fit:cover}
  .ph{display:flex;align-items:center;justify-content:center;color:#a1a1a6}
</style>
