<script>
  import { call, loaderLabel } from './lib.js'
  import { say } from './store.svelte.js'

  let { pack: start = null, onhome } = $props()

  let packs = $state([])
  // svelte-ignore state_referenced_locally
  let packId = $state(start?.id ?? '')
  let type = $state('mod')
  let match = $state(true)
  let query = $state('')
  let hits = $state([])
  let have = $state([])
  let busy = $state(false)
  let working = $state({})
  let error = $state('')
  let timer

  const types = [['mod', 'Mods'], ['resourcepack', 'Resource packs'], ['shaderpack', 'Shaders']]
  const apiType = { mod: 'mod', resourcepack: 'resourcepack', shaderpack: 'shader' }
  const pack = $derived(packs.find((p) => p.id === packId))
  const noMods = $derived(type === 'mod' && pack?.loader === 'vanilla')

  async function search() {
    busy = true
    try {
      const filter = match && pack
      hits = await call('search_mods', {
        query,
        projectType: apiType[type],
        loader: filter && type === 'mod' && pack.loader !== 'vanilla' ? pack.loader : null,
        mcVersion: filter ? pack.mc_version : null
      })
      error = ''
    } catch (e) { error = String(e) }
    busy = false
  }
  async function refreshHave() {
    have = packId ? await call('installed_projects', { id: packId }).catch(() => []) : []
  }
  async function init() {
    packs = await call('list_instances')
    if (!packId && packs.length) packId = packs[0].id
  }
  init()

  // Search again when the type, pack or filter changes. Typing waits 300ms so Modrinth is not hit on every key.
  $effect(() => { type; packId; match; packs.length; search(); refreshHave() })
  function typed() { clearTimeout(timer); timer = setTimeout(search, 300) }

  async function install(h) {
    working[h.project_id] = true
    try {
      const added = await call('install_project', { id: packId, project: h.project_id, kind: type })
      const extra = added.length - 1
      say(added.length ? `Installed ${h.title}${extra > 0 ? ` and ${extra} required ${extra === 1 ? 'mod' : 'mods'}` : ''} in ${pack.name}` : `${h.title} is already in ${pack.name}`)
      await refreshHave()
    } catch (e) { say(String(e), true) }
    working[h.project_id] = false
  }
  const fmt = (n) => (n >= 1e6 ? (n / 1e6).toFixed(1) + 'M' : n >= 1e3 ? Math.round(n / 1e3) + 'k' : n)
</script>

<section class="page">
  <div style="display:flex;justify-content:space-between;align-items:center">
    <h1>Browse</h1>
    {#if packs.length}
      <label class="muted" style="font-size:13px">Install into
        <select class="in" bind:value={packId}>{#each packs as p}<option value={p.id}>{p.name} ({loaderLabel[p.loader]} {p.mc_version})</option>{/each}</select>
      </label>
    {/if}
  </div>

  {#if packs.length === 0}
    <div class="card" style="padding:28px;display:flex;flex-direction:column;gap:10px;align-items:flex-start">
      <div style="font-weight:600">Make a pack first</div>
      <div class="muted">Mods install into a pack so each one keeps its own set.</div>
      <button class="btn solid" onclick={onhome}>Go to Home</button>
    </div>
  {:else}
    <input class="card search" aria-label="Search Modrinth" placeholder="Search Modrinth" bind:value={query} oninput={typed} />
    <div class="tabs">{#each types as [k, label]}<button class:on={type === k} onclick={() => (type = k)}>{label}</button>{/each}</div>
    <label class="muted" style="font-size:13px;display:flex;gap:8px;align-items:center">
      <input type="checkbox" bind:checked={match} /> Only show things that work with {pack ? `${loaderLabel[pack.loader]} ${pack.mc_version}` : 'this pack'}
    </label>
    {#if noMods}<div class="err">This is a Vanilla pack, so mods will not run. Make a Fabric or Quilt pack to use mods.</div>{/if}
    {#if error}<div class="err">{error}</div>{/if}

    <div style="display:flex;flex-direction:column;gap:8px">
      {#each hits as h (h.project_id)}
        {@const isIn = have.includes(h.project_id)}
        <div class="card row">
          {#if h.icon_url}<img src={h.icon_url} alt="" width="44" height="44" />{:else}<div class="ph mono">{h.title[0]}</div>{/if}
          <div style="flex:1;min-width:0">
            <div><b style="font-size:15px">{h.title}</b> <span class="muted" style="font-size:12px;margin-left:6px">by {h.author}</span></div>
            <div style="margin-top:3px;color:#a1a1a6;font-size:13px">{h.description}</div>
          </div>
          <span class="muted" style="font-size:12px;white-space:nowrap">{fmt(h.downloads)} downloads</span>
          <button class="btn accent" disabled={isIn || working[h.project_id] || noMods} onclick={() => install(h)}>
            {isIn ? 'Installed' : working[h.project_id] ? 'Installing...' : 'Install'}
          </button>
        </div>
      {/each}
      {#if !busy && hits.length === 0 && !error}<div class="muted">No results. Try another word, or untick the filter above.</div>{/if}
    </div>
  {/if}
</section>

<style>
  .search{padding:10px 14px;color:var(--text);cursor:text}
  .row{display:flex;align-items:center;gap:14px;padding:12px 14px}
  img,.ph{width:44px;height:44px;border-radius:6px;border:1px solid var(--line2);object-fit:cover}
  .ph{display:flex;align-items:center;justify-content:center;color:#a1a1a6}
</style>
