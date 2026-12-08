<script>
  import { call, loaderLabel, onDrop, fmtTime } from './lib.js'
  import { installs, games, say, play } from './store.svelte.js'
  import Cover from './Cover.svelte'
  let { onopen, onupgrade, onaccount } = $props()

  let packs = $state([])
  let versions = $state([])
  let shared = $state([])
  let adding = $state(false)
  let form = $state({ name: '', loader: 'fabric', mcVersion: '', shared: '' })
  let useShared = $state(false)
  let filter = $state('')
  let incoming = $state(null) // a .mrpack that was dropped: { path, report }
  let others = $state(null) // instances found in other launchers, or a dropped instance folder
  let scanning = $state(false)
  let over = $state(false)
  const loaders = [['fabric', 'Fabric'], ['quilt', 'Quilt'], ['neoforge', 'NeoForge'], ['forge', 'Forge'], ['vanilla', 'Vanilla']]

  const recent = $derived([...packs].filter((p) => p.last_played).sort((a, b) => b.last_played - a.last_played).slice(0, 3))
  const tags = $derived([...new Set(packs.flatMap((p) => p.tags ?? []))].sort())
  const shown = $derived(packs.filter((p) => !filter || (p.tags ?? []).includes(filter)))

  async function load() {
    try { packs = await call('list_instances') } catch (e) { say(String(e), true) }
  }
  load()
  // Reload the list when a download starts or finishes so the Ready chip is right.
  $effect(() => { Object.values(installs).map((e) => e.state).join(); load() })
  $effect(() => { Object.values(games.running).join(); load() })

  async function openForm() {
    adding = true
    shared = (await call('shared_folders').catch(() => [])) ?? []
    if (!versions.length) {
      try { versions = await call('mc_versions'); form.mcVersion = versions[0] } catch (e) { say(String(e), true) }
    }
  }
  async function create() {
    try {
      const p = await call('create_instance', { name: form.name, loader: form.loader, mcVersion: form.mcVersion, shared: useShared && form.shared.trim() ? form.shared.trim() : null })
      adding = false
      form.name = ''
      say(`Created ${p.name}. Downloading game files...`)
      await load()
    } catch (e) { say(String(e), true) }
  }
  async function fav(p) { await call('set_favorite', { id: p.id, favorite: !p.favorite }); await load() }
  const pct = (e) => (e?.total ? Math.round((e.done / e.total) * 100) : 0)

  // Drop a .mrpack here to import it. Berger checks it first and shows what is inside.
  $effect(() => {
    let off
    onDrop(async (e) => {
      if (e.type === 'enter' || e.type === 'over') over = true
      else if (e.type === 'leave') over = false
      else if (e.type === 'drop') {
        over = false
        const path = e.paths?.find((p) => /\.mrpack$/i.test(p))
        if (!path) {
          const found = (await Promise.all((e.paths ?? []).map((p) => call('check_launcher_folder', { path: p }).catch(() => null)))).filter(Boolean)
          if (found.length) others = found
          else if (e.paths?.length) say('Drop mods onto a pack. Drop a .mrpack or another launcher\'s instance folder here to import it.', true)
          return
        }
        try { incoming = { path, report: await call('check_mrpack', { path }) } } catch (err) { say(String(err), true) }
      }
    }).then((f) => (off = f))
    return () => off?.()
  })
  async function findOthers() {
    scanning = true
    others = (await call('scan_launchers').catch(() => [])) ?? []
    scanning = false
    if (!others.length) say('No Prism, MultiMC or CurseForge instances found in the usual places. Drop an instance folder onto this window instead.', true)
  }
  async function importOther(f) {
    try {
      const p = await call('import_launcher', { path: f.path })
      others = null
      say(`Importing ${p.name}. Your original is not touched.`)
      await load()
    } catch (e) { say(String(e), true) }
  }
  async function doImport() {
    try {
      const p = await call('import_mrpack', { path: incoming.path })
      incoming = null
      say(`Importing ${p.name}...`)
      await load()
    } catch (e) { say(String(e), true) }
  }
</script>

<section class="page">
  <div style="display:flex;justify-content:space-between;align-items:center">
    <h1>Home</h1>
    <div style="display:flex;gap:8px">
      <button class="btn" onclick={findOthers} disabled={scanning}>{scanning ? 'Looking...' : 'Import'}</button>
      <button class="btn light" onclick={openForm}>+ New pack</button>
    </div>
  </div>

  {#if others?.length}
    <div class="card form col">
      <div style="display:flex;justify-content:space-between;align-items:center"><div style="font-weight:600">Import from another launcher</div><button class="btn" onclick={() => (others = null)}>Close</button></div>
      <div class="muted" style="font-size:13px">Berger copies the mods, config, worlds, resource packs and settings. The original stays exactly as it is. You can also drop an instance folder on this window.</div>
      {#each others as f (f.path)}
        <div class="line other">
          <div style="flex:1;min-width:0"><b>{f.name}</b> <span class="muted mono" style="font-size:12px">{loaderLabel[f.loader] ?? f.loader} {f.mc_version} · {f.mods} {f.mods === 1 ? 'mod' : 'mods'} · {f.source}</span></div>
          <button class="btn accent" onclick={() => importOther(f)}>Import</button>
        </div>
      {/each}
    </div>
  {/if}

  {#if incoming}
    <div class="card form col">
      <div style="font-weight:600">Import {incoming.report.name} {incoming.report.version}</div>
      <div class="muted">{loaderLabel[incoming.report.loader] ?? incoming.report.loader} {incoming.report.mc_version} · {incoming.report.files} mods and files to download · {incoming.report.overrides} config files</div>
      {#each incoming.report.problems as pr}<div class="err">{pr}</div>{/each}
      <div style="display:flex;gap:8px">
        <button class="btn solid" disabled={incoming.report.problems.length > 0} onclick={doImport}>Import</button>
        <button class="btn" onclick={() => (incoming = null)}>Cancel</button>
      </div>
    </div>
  {/if}

  {#if adding}
    <form class="card form col" onsubmit={(e) => { e.preventDefault(); create() }}>
      <div class="line">
        <input class="in" style="flex:1" placeholder="Pack name" aria-label="Pack name" bind:value={form.name} required />
        <select class="in" aria-label="Mod loader" bind:value={form.loader}>{#each loaders as [k, v]}<option value={k}>{v}</option>{/each}</select>
        <select class="in" aria-label="Minecraft version" bind:value={form.mcVersion}>{#each versions as v}<option>{v}</option>{/each}</select>
      </div>
      {#if form.loader !== 'vanilla'}
        <label class="muted" style="display:flex;gap:8px;align-items:center;font-size:13px">
          <input type="checkbox" bind:checked={useShared} /> Share one mods folder with other packs
          {#if useShared}<input class="in" list="shared" placeholder="Folder name" aria-label="Shared mods folder name" bind:value={form.shared} /><datalist id="shared">{#each shared as s}<option value={s}></option>{/each}</datalist>{/if}
        </label>
      {/if}
      <div class="line"><button class="btn solid">Create</button><button type="button" class="btn" onclick={() => (adding = false)}>Cancel</button></div>
    </form>
  {/if}

  {#if recent.length && packs.length > 1}
    <div>
      <div class="label" style="margin-bottom:8px">JUMP BACK IN</div>
      <div class="strip">
        {#each recent as p (p.id)}
          <button class="card jump" onclick={() => onopen(p)}><b>{p.name}</b><span class="muted mono" style="font-size:12px">{loaderLabel[p.loader] ?? p.loader} {p.mc_version} · {fmtTime(p.playtime_secs ?? 0)}</span></button>
        {/each}
      </div>
    </div>
  {/if}

  {#if tags.length}
    <div class="line" style="flex-wrap:wrap">
      <button class="chip tag" class:accent={!filter} onclick={() => (filter = '')}>All</button>
      {#each tags as t}<button class="chip tag" class:accent={filter === t} onclick={() => (filter = filter === t ? '' : t)}>{t}</button>{/each}
    </div>
  {/if}

  {#if packs.length === 0 && !adding}
    <div class="card empty">
      <div style="font-weight:600">No packs yet</div>
      <div class="muted">A pack is its own Minecraft setup with its own mods, shaders and worlds. Berger downloads the game for it. Have a .mrpack file, or a pack in another launcher? Drop it here, or press Import.</div>
      <button class="btn solid" onclick={openForm}>Create a pack</button>
    </div>
  {/if}

  <div class="grid">
    {#each shown as p (p.id)}
      {@const e = installs[p.id]}
      {@const ready = p.ready || e?.state === 'done'}
      <div class="card pack">
        <div class="covw"><Cover pack={p} height={92} radius={5} /></div>
        <button class="open" onclick={() => onopen(p)} aria-label="Open {p.name}">
          <div class="mono badge">{p.name[0]}</div>
          <div style="flex:1;min-width:0">
            <div style="font-size:15px;font-weight:600">{p.name}</div>
            <div class="mono muted" style="font-size:12px;margin-top:3px">{loaderLabel[p.loader] ?? p.loader} {p.mc_version}</div>
          </div>
        </button>
        <button class="star" class:on={p.favorite} aria-label="Pin {p.name}" aria-pressed={p.favorite} onclick={() => fav(p)}>★</button>
        <div class="state">
          {#if e?.state === 'running'}
            <div style="display:flex;justify-content:space-between;font-size:12px"><span>Downloading: {e.stage}</span><span class="muted">{e.done}/{e.total}</span></div>
            <div class="bar"><i style="width:{pct(e)}%"></i></div>
          {:else if e?.state === 'error'}
            <span class="chip bad">Download failed</span><button class="btn" onclick={() => call('install_game', { id: p.id })}>Retry</button>
          {:else if games.running[p.id]}
            <span class="chip accent">Playing</span>
          {:else if ready}
            <span class="chip accent">Ready</span>{#if p.playtime_secs}<span class="muted" style="font-size:12px">{fmtTime(p.playtime_secs)}</span>{/if}
          {:else}
            <span class="chip">Needs download</span><button class="btn" onclick={() => call('install_game', { id: p.id })}>Download</button>
          {/if}
        </div>
        <div style="display:flex;gap:8px">
          {#if games.running[p.id]}
            <button class="btn" style="flex:1" onclick={() => call('kill_game', { id: p.id })}>Stop</button>
          {:else}
            <button class="btn solid" style="flex:1" disabled={!ready} onclick={() => play(p, onaccount)}>Play</button>
          {/if}
          <button class="btn" onclick={() => onopen(p)}>Open</button>
          <button class="btn" onclick={() => onupgrade(p)}>Upgrade</button>
        </div>
      </div>
    {/each}
  </div>
</section>

{#if over}<div class="overlay"><div><b>Drop a .mrpack or an instance folder to import it</b></div></div>{/if}

<style>
  .grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(260px,1fr));gap:14px}
  .pack{padding:14px;display:grid;grid-template-columns:1fr auto;gap:12px;align-content:start}
  .open{display:flex;align-items:center;gap:12px;background:none;border:0;text-align:left;padding:0;min-width:0}
  .badge{width:40px;height:40px;border:1px solid var(--line2);border-radius:6px;display:flex;align-items:center;justify-content:center;font-size:16px;color:#a1a1a6}
  .star{background:none;border:0;font-size:16px;color:var(--line2)}
  .star.on{color:var(--accent)}
  .state{grid-column:1/-1;display:flex;flex-direction:column;gap:6px;min-height:26px}
  .state:has(.chip){flex-direction:row;align-items:center;justify-content:space-between}
  .pack > div:last-child,.covw{grid-column:1/-1}
  .other{padding:6px 0;border-top:1px solid var(--line)}
  .form{display:flex;gap:10px;padding:14px}
  .form.col{flex-direction:column}
  .line{display:flex;gap:10px;align-items:center}
  .empty{padding:28px;display:flex;flex-direction:column;align-items:flex-start;gap:10px}
  .strip{display:grid;grid-template-columns:repeat(auto-fill,minmax(220px,1fr));gap:10px}
  .jump{padding:12px 14px;display:flex;flex-direction:column;gap:4px;text-align:left;color:var(--text)}
  .jump:hover{border-color:var(--accent)}
  .tag{background:none;cursor:pointer}
  .overlay{position:fixed;inset:0;left:232px;background:rgba(12,12,13,.86);border:2px dashed var(--accent);display:flex;align-items:center;justify-content:center;font-size:18px;z-index:40;pointer-events:none}
</style>
