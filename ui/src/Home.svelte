<script>
  import { call, loaderLabel } from './lib.js'
  let { onupgrade } = $props()

  let packs = $state([])
  let versions = $state([])
  let error = $state('')
  let adding = $state(false)
  let form = $state({ name: '', loader: 'fabric', mcVersion: '' })

  async function load() {
    try { packs = await call('list_instances'); error = '' } catch (e) { error = String(e) }
  }
  async function openForm() {
    adding = true
    if (!versions.length) {
      try { versions = await call('mc_versions'); form.mcVersion = versions[0] } catch (e) { error = String(e) }
    }
  }
  async function create() {
    try { await call('create_instance', form); adding = false; form.name = ''; await load() } catch (e) { error = String(e) }
  }
  async function fav(p) { await call('set_favorite', { id: p.id, favorite: !p.favorite }); await load() }
  load()
</script>

<section class="page">
  <div style="display:flex;justify-content:space-between;align-items:center">
    <h1>Home</h1>
    <button class="btn light" onclick={openForm}>+ New pack</button>
  </div>

  {#if error}<div class="err">{error}</div>{/if}

  {#if adding}
    <form class="card form" onsubmit={(e) => { e.preventDefault(); create() }}>
      <input placeholder="Pack name" bind:value={form.name} required />
      <select bind:value={form.loader}>
        {#each Object.entries(loaderLabel) as [k, v]}<option value={k}>{v}</option>{/each}
      </select>
      <select bind:value={form.mcVersion}>
        {#each versions as v}<option>{v}</option>{/each}
      </select>
      <button class="btn solid">Create</button>
      <button type="button" class="btn" onclick={() => (adding = false)}>Cancel</button>
    </form>
  {/if}

  {#if packs.length === 0 && !adding}
    <div class="card empty">
      <div style="font-weight:600">No packs yet</div>
      <div class="muted">Make your first pack and add mods from Browse.</div>
      <button class="btn solid" onclick={openForm}>Create a pack</button>
    </div>
  {/if}

  <div class="grid">
    {#each packs as p (p.id)}
      <div class="card pack">
        <div style="display:flex;align-items:center;gap:12px">
          <div class="mono badge">{p.name[0]}</div>
          <div style="flex:1;min-width:0">
            <div style="font-size:15px;font-weight:600">{p.name}</div>
            <div class="mono muted" style="font-size:12px;margin-top:3px">{loaderLabel[p.loader] ?? p.loader} {p.mc_version}</div>
          </div>
          <button class="star" class:on={p.favorite} aria-label="Favorite" aria-pressed={p.favorite} onclick={() => fav(p)}>★</button>
        </div>
        <div style="display:flex;gap:8px">
          <button class="btn solid" style="flex:1" disabled title="Launching arrives once Microsoft login is approved">Play</button>
          <button class="btn" onclick={() => onupgrade(p)}>Upgrade</button>
        </div>
      </div>
    {/each}
  </div>
</section>

<style>
  .grid{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:14px}
  .pack{padding:14px;display:flex;flex-direction:column;gap:12px}
  .badge{width:40px;height:40px;border:1px solid var(--line2);border-radius:6px;display:flex;align-items:center;justify-content:center;font-size:16px;color:#a1a1a6}
  .star{background:none;border:0;font-size:16px;color:var(--line2)}
  .star.on{color:var(--accent)}
  .form{display:flex;gap:10px;padding:14px}
  .form input{flex:1;background:var(--bg);border:1px solid var(--line2);border-radius:6px;padding:7px 10px}
  .form select{background:var(--bg);border:1px solid var(--line2);border-radius:6px;padding:7px 10px}
  .empty{padding:28px;display:flex;flex-direction:column;align-items:flex-start;gap:10px}
</style>
