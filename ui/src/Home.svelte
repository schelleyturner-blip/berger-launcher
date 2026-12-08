<script>
  import { call, loaderLabel } from './lib.js'
  import { installs, say } from './store.svelte.js'
  let { onopen, onupgrade } = $props()

  let packs = $state([])
  let versions = $state([])
  let adding = $state(false)
  let form = $state({ name: '', loader: 'fabric', mcVersion: '' })
  const loaders = [['fabric', 'Fabric'], ['quilt', 'Quilt'], ['vanilla', 'Vanilla'], ['neoforge', 'NeoForge (soon)'], ['forge', 'Forge (soon)']]

  async function load() {
    try { packs = await call('list_instances') } catch (e) { say(String(e), true) }
  }
  load()
  // Reload the list when a download starts or finishes so the Ready chip is right.
  $effect(() => { Object.values(installs).map((e) => e.state).join(); load() })

  async function openForm() {
    adding = true
    if (!versions.length) {
      try { versions = await call('mc_versions'); form.mcVersion = versions[0] } catch (e) { say(String(e), true) }
    }
  }
  async function create() {
    try {
      const p = await call('create_instance', form)
      adding = false
      form.name = ''
      say(`Created ${p.name}. Downloading game files...`)
      await load()
    } catch (e) { say(String(e), true) }
  }
  async function fav(p) { await call('set_favorite', { id: p.id, favorite: !p.favorite }); await load() }
  const pct = (e) => (e?.total ? Math.round((e.done / e.total) * 100) : 0)
</script>

<section class="page">
  <div style="display:flex;justify-content:space-between;align-items:center">
    <h1>Home</h1>
    <button class="btn light" onclick={openForm}>+ New pack</button>
  </div>

  {#if adding}
    <form class="card form" onsubmit={(e) => { e.preventDefault(); create() }}>
      <input class="in" style="flex:1" placeholder="Pack name" bind:value={form.name} required />
      <select class="in" bind:value={form.loader}>
        {#each loaders as [k, v]}<option value={k} disabled={k === 'forge' || k === 'neoforge'}>{v}</option>{/each}
      </select>
      <select class="in" bind:value={form.mcVersion}>{#each versions as v}<option>{v}</option>{/each}</select>
      <button class="btn solid">Create</button>
      <button type="button" class="btn" onclick={() => (adding = false)}>Cancel</button>
    </form>
  {/if}

  {#if packs.length === 0 && !adding}
    <div class="card empty">
      <div style="font-weight:600">No packs yet</div>
      <div class="muted">A pack is its own Minecraft setup with its own mods, shaders and worlds. Berger downloads the game for it.</div>
      <button class="btn solid" onclick={openForm}>Create a pack</button>
    </div>
  {/if}

  <div class="grid">
    {#each packs as p (p.id)}
      {@const e = installs[p.id]}
      <div class="card pack">
        <button class="open" onclick={() => onopen(p)} aria-label="Open {p.name}">
          <div class="mono badge">{p.name[0]}</div>
          <div style="flex:1;min-width:0">
            <div style="font-size:15px;font-weight:600">{p.name}</div>
            <div class="mono muted" style="font-size:12px;margin-top:3px">{loaderLabel[p.loader] ?? p.loader} {p.mc_version}</div>
          </div>
        </button>
        <button class="star" class:on={p.favorite} aria-label="Favorite" aria-pressed={p.favorite} onclick={() => fav(p)}>★</button>
        <div class="state">
          {#if e?.state === 'running'}
            <div style="display:flex;justify-content:space-between;font-size:12px"><span>Downloading: {e.stage}</span><span class="muted">{e.done}/{e.total}</span></div>
            <div class="bar"><i style="width:{pct(e)}%"></i></div>
          {:else if e?.state === 'error'}
            <span class="chip bad">Download failed</span><button class="btn" onclick={() => call('install_game', { id: p.id })}>Retry</button>
          {:else if p.ready || e?.state === 'done'}
            <span class="chip accent">Ready</span>
          {:else}
            <span class="chip">Needs download</span><button class="btn" onclick={() => call('install_game', { id: p.id })}>Download</button>
          {/if}
        </div>
        <div style="display:flex;gap:8px">
          <button class="btn solid" style="flex:1" disabled title="Launching arrives once Microsoft login is approved">Play</button>
          <button class="btn" onclick={() => onopen(p)}>Open</button>
          <button class="btn" onclick={() => onupgrade(p)}>Upgrade</button>
        </div>
      </div>
    {/each}
  </div>
</section>

<style>
  .grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(260px,1fr));gap:14px}
  .pack{padding:14px;display:grid;grid-template-columns:1fr auto;gap:12px;align-content:start}
  .open{display:flex;align-items:center;gap:12px;background:none;border:0;text-align:left;padding:0;min-width:0}
  .badge{width:40px;height:40px;border:1px solid var(--line2);border-radius:6px;display:flex;align-items:center;justify-content:center;font-size:16px;color:#a1a1a6}
  .star{background:none;border:0;font-size:16px;color:var(--line2)}
  .star.on{color:var(--accent)}
  .state{grid-column:1/-1;display:flex;flex-direction:column;gap:6px;min-height:26px}
  .state:has(.chip){flex-direction:row;align-items:center;justify-content:space-between}
  .pack > div:last-child{grid-column:1/-1}
  .form{display:flex;gap:10px;padding:14px}
  .empty{padding:28px;display:flex;flex-direction:column;align-items:flex-start;gap:10px}
</style>
