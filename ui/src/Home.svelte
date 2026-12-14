<script>
  import MascotMenu from './MascotMenu.svelte'
  let mmenu = $state(null)
  import { tick } from 'svelte'
  import { call, loaderLabel, onDrop, fmtTime, fmtDate } from './lib.js'
  import { installs, games, say, play, notes, shell, packStatus, setBar, talk, poke, greet, accounts, stopGame } from './store.svelte.js'
  import Cover from './Cover.svelte'
  import FromCode from './FromCode.svelte'
  import PackIcon from './PackIcon.svelte'
  import Mascot from './Mascot.svelte'
  let { onopen, onupgrade, onaccount, onbrowse } = $props()

  let packs = $state([])
  let versions = $state([])
  let shared = $state([])
  let adding = $state(false)
  let form = $state({ name: '', loader: 'fabric', mcVersion: '', shared: '' })
  let useShared = $state(false)
  let filter = $state('')
  let search = $state('')
  let onlyUpdates = $state(false)
  let view = $state('grid')
  try { view = localStorage.getItem('berger-home-view') || 'grid' } catch {}
  const setView = (v) => { view = v; try { localStorage.setItem('berger-home-view', v) } catch {} }
  let searchBox
  let searchOpen = $state(false)
  async function openSearch() {
    searchOpen = true
    await tick()
    searchBox?.focus()
  }
  // Leaving the box empty folds it back to the icon.
  function closeSearch() { if (!search.trim()) searchOpen = false }
  let incoming = $state(null) // a .mrpack that was dropped: { path, report }
  let pickNote = $state('')
  let typedPath = $state('')
  let others = $state(null) // instances found in other launchers, or a dropped instance folder
  let scanning = $state(false)
  let over = $state(false)
  let codeOpen = $state(false) // the paste-a-code dialog
  const loaders = [['fabric', 'Fabric'], ['quilt', 'Quilt'], ['neoforge', 'NeoForge'], ['forge', 'Forge'], ['vanilla', 'Vanilla']]

  const recent = $derived([...packs].filter((p) => p.last_played).sort((a, b) => b.last_played - a.last_played).slice(0, 3))
  const tags = $derived([...new Set(packs.flatMap((p) => p.tags ?? []))].sort())
  const updating = $derived(new Set(notes.items.filter((n) => n.kind === 'mods').map((n) => n.pack)))
  // The mascot next to the title says how things stand: a face and one short line.
  const mood = $derived.by(() => {
    const running = Object.values(games.running).filter(Boolean).length
    const broken = packs.filter((p) => packStatus(p) === 'bad').length
    const n = notes.items.length
    if (broken) return { face: 'worried', line: broken === 1 ? 'One pack needs a look' : `${broken} packs need a look` }
    if (running) return { face: 'cool', line: running === 1 ? 'Minecraft is running' : `${running} games are running` }
    if (n) return { face: 'excited', line: n === 1 ? '1 update ready' : `${n} updates ready` }
    if (!packs.length) return { face: 'happy', line: 'Make your first pack to get started' }
    return { face: 'happy', line: 'Everything is up to date' }
  })
  const face = $derived(talk.face || mood.face)
  // Say hello once the account name is known, or after a moment if nobody is signed in.
  $effect(() => {
    const t = setTimeout(greet, accounts.list.length ? 0 : 2500)
    return () => clearTimeout(t)
  })
  const shown = $derived(packs.filter((p) => (!filter || (p.tags ?? []).includes(filter)) && (!onlyUpdates || updating.has(p.id)) && p.name.toLowerCase().includes(search.trim().toLowerCase())))
  const filtering = $derived(!!(filter || onlyUpdates || search.trim()))

  async function load() {
    try { packs = await call('list_instances') } catch (e) { say(String(e), true) }
  }
  load()
  $effect(() => { setBar('home', { utility: [{ label: 'Add from pack code', icon: 'code', run: () => (codeOpen = true) }, { label: scanning ? 'Looking...' : 'Import a pack', icon: 'import', disabled: scanning, run: findOthers }], primary: { label: 'New Pack', run: openForm } }) })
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
          const found = (await Promise.all((e.paths ?? []).map((p) => call('scan_launcher_folder', { path: p }).catch(() => [])))).flat()
          if (found.length) { others = found; pickNote = '' }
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
    pickNote = others.length ? '' : 'Nothing found in the usual places for Prism, MultiMC, the CurseForge app or the Modrinth App. Choose the folder yourself below.'
    scanning = false
  }
  // Look inside a folder the person chose, and list every pack in it so one can be picked.
  async function lookIn(path) {
    if (!path) return
    const found = (await call('scan_launcher_folder', { path }).catch(() => [])) ?? []
    pickNote = found.length ? '' : 'No packs found in that folder. Pick the launcher\'s data folder (like ModrinthApp) or the folder of one pack.'
    if (found.length) others = found
  }
  async function chooseFolder() {
    const path = await call('pick_folder', { title: 'Choose a launcher folder or a pack folder' }).catch(() => null)
    await lookIn(path)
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

{#if mmenu}<MascotMenu x={mmenu.x} y={mmenu.y} onclose={() => (mmenu = null)} />{/if}
{#if codeOpen}<FromCode onclose={() => (codeOpen = false)} ondone={() => { codeOpen = false; load() }} />{/if}

<section class="page">
  <div class="titlebar">
    <div class="hello">
      <button class="mbtn" onclick={poke} oncontextmenu={(e) => { e.preventDefault(); mmenu = { x: e.clientX, y: e.clientY } }} aria-label="Tickle the mascot"><Mascot face={face} size={52} /></button>
      <div><h1>Home</h1><div class="muted hline" role="status">{mood.line}</div></div>
      {#if talk.text}<div class="bubble" role="status">{talk.text}</div>{/if}
    </div>
    <div class="seg2" role="group" aria-label="Layout">
      <button class:on={view === 'grid'} aria-pressed={view === 'grid'} onclick={() => setView('grid')}>Grid</button>
      <button class:on={view === 'table'} aria-pressed={view === 'table'} onclick={() => setView('table')}>Table</button>
    </div>
  </div>

  <div class="fbar">
    <div class="chips">
      <button class="chip" class:on={onlyUpdates} aria-pressed={onlyUpdates} onclick={() => (onlyUpdates = !onlyUpdates)}>Pending updates <span class="tnum">{updating.size}</span></button>
      {#each tags as t}<button class="chip" class:on={filter === t} aria-pressed={filter === t} onclick={() => (filter = filter === t ? '' : t)}>{t}</button>{/each}
    </div>
    <div class="find" class:open={searchOpen} role="search">
      <button class="fico" aria-label="Search packs" aria-expanded={searchOpen} onclick={() => (searchOpen ? searchBox?.focus() : openSearch())}>
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" aria-hidden="true"><circle cx="11" cy="11" r="7" /><path d="M20 20l-4-4" /></svg>
        {#if !searchOpen}<span class="tip" role="tooltip">Search</span>{/if}
      </button>
      <input bind:this={searchBox} tabindex={searchOpen ? 0 : -1} placeholder="Filter packs" aria-label="Filter packs" bind:value={search} onblur={closeSearch} onkeydown={(e) => { if (e.key === 'Escape') { search = ''; searchOpen = false; e.currentTarget.blur() } }} />
      {#if search}<button class="fx" aria-label="Clear search" onmousedown={(e) => e.preventDefault()} onclick={() => { search = ''; searchBox?.focus() }}>
        <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18" /></svg>
      </button>{/if}
    </div>
  </div>

  {#if others}
    <div class="card form col">
      <div style="display:flex;justify-content:space-between;align-items:center"><div style="font-weight:500">Import from another launcher</div><button class="btn" onclick={() => (others = null)}>Close</button></div>
      <div class="muted" style="font-size:13px">Works with Prism, MultiMC, the CurseForge app and the Modrinth App. Berger copies the mods, config, worlds, resource packs and settings. The original stays exactly as it is.</div>
      {#if pickNote}<div class="err">{pickNote}</div>{/if}
      <div class="line">
        <button class="btn primary" onclick={chooseFolder}>Choose a folder...</button>
        <form class="line" style="flex:1;min-width:0" onsubmit={(e) => { e.preventDefault(); lookIn(typedPath.trim()) }}>
          <input class="in" style="flex:1;min-width:0" placeholder="or paste a folder path" aria-label="Folder path" bind:value={typedPath} />
          <button class="btn" disabled={!typedPath.trim()}>Look</button>
        </form>
      </div>
      {#each others as f (f.path)}
        <div class="line other">
          <div style="flex:1;min-width:0"><b>{f.name}</b> <span class="muted mono" style="font-size:12px">{loaderLabel[f.loader] ?? f.loader} {f.mc_version} · {f.mods} {f.mods === 1 ? 'mod' : 'mods'} · {f.source}</span></div>
          <button class="btn" onclick={() => importOther(f)}>Import</button>
        </div>
      {/each}
    </div>
  {/if}

  {#if incoming}
    <div class="card form col">
      <div style="font-weight:500">Import {incoming.report.name} {incoming.report.version}</div>
      <div class="muted">{loaderLabel[incoming.report.loader] ?? incoming.report.loader} {incoming.report.mc_version} · {incoming.report.files} mods and files to download · {incoming.report.overrides} config files</div>
      {#each incoming.report.problems as pr}<div class="err">{pr}</div>{/each}
      <div style="display:flex;gap:8px">
        <button class="btn primary" disabled={incoming.report.problems.length > 0} onclick={doImport}>Import</button>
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
      <div class="line"><button class="btn primary">Create</button><button type="button" class="btn" onclick={() => (adding = false)}>Cancel</button><span style="flex:1"></span><button type="button" class="btn" onclick={() => { shell.browseType = 'modpack'; adding = false; onbrowse?.() }}>Get a modpack from Modrinth</button></div>
    </form>
  {/if}

  {#if recent.length && packs.length > 1 && !filtering}
    <div>
      <div class="kicker" style="margin-bottom:8px">Jump back in</div>
      <div class="strip">
        {#each recent as p (p.id)}
          <button class="jump" onclick={() => onopen(p)}>
            <PackIcon pack={p} size={22} status={packStatus(p) === 'idle' ? '' : packStatus(p)} />
            <span class="jn">{p.name}</span>
            <span class="meta tnum">{loaderLabel[p.loader] ?? p.loader} {p.mc_version} · {fmtTime(p.playtime_secs ?? 0)}</span>
          </button>
        {/each}
      </div>
    </div>
  {/if}

  {#if packs.length === 0 && !adding}
    <div class="card empty">
      <div style="font-weight:500;font-size:15px">No packs yet</div>
      <div class="muted">A pack is its own Minecraft setup with its own mods, shaders and worlds. Berger downloads the game for it. Have a .mrpack file, or a pack in another launcher? Drop it here, or press Import.</div>
      <button class="btn primary lg" onclick={openForm}>Create a pack</button>
    </div>
  {:else if shown.length === 0}
    <div class="muted">No packs match. Clear the filters above to see them all.</div>
  {/if}

  {#snippet action(p, e, ready)}
    {#if games.running[p.id]}
      <button class="btn lg play" onclick={() => stopGame(p.id)}>Stop</button>
    {:else if e?.state === 'error'}
      <button class="btn lg play" onclick={() => call('install_game', { id: p.id })}>Retry</button>
    {:else if ready}
      <button class="btn primary go lg play" onclick={() => play(p, onaccount)}>
        <svg width="12" height="12" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M7 4l13 8-13 8z" /></svg>Play
      </button>
    {:else if e?.state === 'running'}
      <button class="btn lg play" disabled>Downloading</button>
    {:else}
      <button class="btn lg play" onclick={() => call('install_game', { id: p.id })}>Download</button>
    {/if}
  {/snippet}

  {#if view === 'grid'}
    <div class="grid">
      {#each shown as p (p.id)}
        {@const e = installs[p.id]}
        {@const ready = p.ready || e?.state === 'done'}
        {@const st = packStatus(p)}
        <article class="pack {st}">
          <button class="thumb" onclick={() => onopen(p)} aria-label="Open {p.name}"><Cover pack={p} /></button>
          <div class="pbody">
            <div class="trow">
              <button class="title" onclick={() => onopen(p)}>{p.name}</button>
              <button class="star" class:on={p.favorite} aria-label="Pin {p.name}" aria-pressed={p.favorite} onclick={() => fav(p)}>
                <svg width="14" height="14" viewBox="0 0 24 24" fill={p.favorite ? 'currentColor' : 'none'} stroke="currentColor" stroke-width="1.6" stroke-linejoin="round" aria-hidden="true"><path d="M12 3l2.7 5.6 6.1.8-4.5 4.2 1.1 6.1L12 16.8 6.6 19.7l1.1-6.1L3.2 9.4l6.1-.8z" /></svg>
              </button>
            </div>
            <div class="meta tnum">{shell.counts[p.id] ?? 0} mods · {loaderLabel[p.loader] ?? p.loader} {p.mc_version}</div>
            {#if e?.state === 'running'}
              <div class="meta tnum" style="display:flex;justify-content:space-between"><span>Downloading: {e.stage}</span><span>{e.done}/{e.total}</span></div>
              <div class="eatsm"><Mascot face="happy" size={34} label="The Berger mascot while the game downloads" /><div class="bar"><i style="width:{pct(e)}%"></i></div></div>
            {:else if e?.state === 'error'}<div class="err" style="font-size:12px">Download failed</div>
            {:else if updating.has(p.id)}<div class="meta" style="display:flex;align-items:center;gap:8px"><span class="sdot warn"></span>Updates waiting</div>
            {:else if !ready}<div class="meta">Needs download</div>
            {:else if p.playtime_secs}<div class="meta tnum">{fmtTime(p.playtime_secs)} played</div>
            {:else}<div class="meta">Not played yet</div>{/if}
            {@render action(p, e, ready)}
          </div>
        </article>
      {/each}
    </div>
  {:else if shown.length}
    <div class="table panel" role="table" aria-label="Packs">
      <div class="trh kicker" role="row"><span></span><span>Pack</span><span>Loader</span><span class="r">Mods</span><span>Last played</span><span class="r">Played</span><span></span></div>
      {#each shown as p (p.id)}
        {@const e = installs[p.id]}
        {@const ready = p.ready || e?.state === 'done'}
        {@const st = packStatus(p)}
        <div class="tr" role="row">
          <span title={st === 'ok' ? 'Healthy' : st === 'warn' ? 'Update available' : st === 'bad' ? 'Needs attention' : 'Not launched yet'}><PackIcon pack={p} size={22} status={st === 'idle' ? '' : st} /></span>
          <button class="title" onclick={() => onopen(p)}>{p.name}</button>
          <span class="meta tnum">{loaderLabel[p.loader] ?? p.loader} {p.mc_version}</span>
          <span class="r tnum">{shell.counts[p.id] ?? 0}</span>
          <span class="meta tnum">{p.last_played ? fmtDate(p.last_played) : 'Never'}</span>
          <span class="r meta tnum">{p.playtime_secs ? fmtTime(p.playtime_secs) : ''}</span>
          {@render action(p, e, ready)}
        </div>
      {/each}
    </div>
  {/if}
</section>

{#if over}<div class="overlay"><div><b>Drop a .mrpack or an instance folder to import it</b></div></div>{/if}

<style>
  .hello{display:flex;align-items:center;gap:12px;flex-wrap:wrap;min-width:0}
  .mbtn{background:none;border:0;padding:0;border-radius:6px;line-height:0}
  .mbtn:active{transform:scale(.94)}
  .bubble{position:relative;max-width:340px;padding:6px 10px;border:1px solid var(--line-strong);border-radius:6px;background:var(--bg-raised);font-size:13px;line-height:18px;animation:pop var(--t-hover, .12s) ease-out}
  .bubble::before{content:'';position:absolute;left:-5px;top:50%;width:8px;height:8px;margin-top:-4px;background:var(--bg-raised);border-left:1px solid var(--line-strong);border-bottom:1px solid var(--line-strong);transform:rotate(45deg)}
  @keyframes pop{from{opacity:0;transform:translateX(-4px)}}
  .hline{font-size:12px;line-height:16px}
  .titlebar{display:flex;justify-content:space-between;align-items:center}
  .seg2{display:flex;border:1px solid var(--line-strong);border-radius:var(--r-ctl);overflow:hidden}
  .seg2 button{height:26px;padding:0 12px;background:none;border:0;color:var(--text-2)}
  .seg2 button+button{border-left:1px solid var(--line-strong)}
  .seg2 button.on{background:var(--bg-selected);color:var(--text-1)}
  .fbar{display:flex;align-items:flex-start;gap:12px;min-height:30px}
  .fbar .chips{flex:1;min-width:0}
  /* The search is an icon on the right. It opens leftward, and anything it runs into wraps down. */
  .find{position:relative;margin-left:auto;display:flex;align-items:center;flex-shrink:0;height:30px;width:30px;border:1px solid transparent;border-radius:var(--r-ctl);background:transparent;color:var(--text-2);overflow:visible;transition:width var(--t-search) var(--ease),background-color var(--t-hover) var(--ease),border-color var(--t-hover) var(--ease)}
  .find:not(.open):hover{background:var(--bg-hover);color:var(--text-1)}
  .find.open{width:min(320px,100%);background:var(--bg-input);border-color:var(--line-strong);color:var(--text-3)}
  .find:focus-within{outline:2px solid var(--accent-ring);outline-offset:2px}
  .fico{position:relative;display:inline-flex;align-items:center;justify-content:center;width:28px;height:28px;flex-shrink:0;padding:0;background:none;border:0;color:inherit}
  .find input{flex:1;min-width:0;width:0;border:0;background:none;height:100%;outline:0;padding:0;color:var(--text-1);cursor:text;opacity:0;transition:opacity var(--t-hover) var(--ease)}
  .find.open input{opacity:1;width:auto}
  .fx{display:inline-flex;align-items:center;justify-content:center;width:24px;height:24px;margin-right:2px;background:none;border:0;border-radius:var(--r-ctl);color:var(--text-3)}
  .fx:hover{background:var(--bg-hover);color:var(--text-1)}
  .tip{position:absolute;top:calc(100% + 6px);right:0;z-index:90;width:max-content;padding:4px 8px;background:var(--bg-overlay);border:1px solid var(--line-strong);border-radius:var(--r-ctl);font-size:12px;color:var(--text-1);opacity:0;visibility:hidden;pointer-events:none;transition:opacity var(--t-hover) var(--ease)}
  .fico:hover .tip,.fico:focus-visible .tip{opacity:1;visibility:visible}
  .sr{position:absolute;width:1px;height:1px;overflow:hidden;clip:rect(0 0 0 0)}
  .chips{display:flex;gap:8px;flex-wrap:wrap}
  .eatsm{display:flex;align-items:center;gap:10px}
  .eatsm .bar{flex:1}
  .grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(256px,1fr));gap:16px}
  .pack{position:relative;display:flex;flex-direction:column;background:var(--bg-raised);border:1px solid var(--line);border-radius:var(--r-panel);overflow:hidden;transition:border-color var(--t-hover) var(--ease),transform var(--t-hover) var(--ease);animation:rise var(--t-page) var(--ease) backwards}
  .pack:hover{transform:translateY(-1px)}
  .grid>:nth-child(2) .pack,.grid>.pack:nth-child(2){animation-delay:30ms}
  .grid>:nth-child(3) .pack,.grid>.pack:nth-child(3){animation-delay:60ms}
  .grid>:nth-child(4) .pack,.grid>.pack:nth-child(4){animation-delay:90ms}
  .grid>:nth-child(5) .pack,.grid>.pack:nth-child(5){animation-delay:120ms}
  .grid>:nth-child(6) .pack,.grid>.pack:nth-child(6){animation-delay:150ms}
  .grid>:nth-child(7) .pack,.grid>.pack:nth-child(7){animation-delay:180ms}
  .grid>:nth-child(8) .pack,.grid>.pack:nth-child(8){animation-delay:210ms}
  .pack:hover{border-color:var(--line-strong)}
  .pack::before{content:'';position:absolute;left:0;top:0;bottom:0;width:3px;background:var(--line-strong);z-index:1}
  .pack.ok::before{background:var(--ok)}.pack.warn::before{background:var(--warn)}.pack.bad::before{background:var(--bad)}
  .thumb{display:block;padding:0;border:0;background:none;border-bottom:1px solid var(--line)}
  .pbody{display:flex;flex-direction:column;gap:4px;padding:12px 12px 12px 16px}
  .trow{display:flex;align-items:center;justify-content:space-between;gap:8px}
  .title{background:none;border:0;padding:0;text-align:left;font-size:15px;line-height:20px;font-weight:500;color:var(--text-1);min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
  .title:hover{text-decoration:underline}
  .star{background:none;border:0;padding:2px;color:var(--text-3);display:flex}
  .star.on,.star:hover{color:var(--text-1)}
  .play{margin-top:8px;width:100%}
  .strip{display:flex;gap:8px;overflow-x:auto;padding-bottom:2px}
  .jump{display:flex;align-items:center;gap:8px;height:36px;padding:0 12px;flex-shrink:0;background:var(--bg-raised);border:1px solid var(--line);border-radius:var(--r-panel);color:var(--text-1);transition:border-color var(--t-hover) var(--ease)}
  .jump:hover{border-color:var(--line-strong)}
  .jn{font-weight:500}
  .table{overflow:hidden}
  .trh,.tr{display:grid;grid-template-columns:24px minmax(0,2fr) minmax(0,1.2fr) 56px minmax(0,1fr) 88px 96px;gap:12px;align-items:center;padding:0 16px}
  .trh{height:32px;border-bottom:1px solid var(--line)}
  .tr{height:44px;border-bottom:1px solid var(--line-faint)}
  .tr:last-child{border-bottom:0}
  .tr:hover{background:var(--bg-hover)}
  .tr .play{margin:0;height:28px}
  .r{text-align:right}
  .other{padding:6px 0;border-top:1px solid var(--line)}
  .form{display:flex;gap:12px;padding:16px}
  .form.col{flex-direction:column}
  .line{display:flex;gap:12px;align-items:center}
  .empty{padding:24px;display:flex;flex-direction:column;align-items:flex-start;gap:12px}
  .overlay{position:fixed;inset:0;left:240px;background:color-mix(in srgb,var(--bg-base) 88%,transparent);border:2px dashed var(--accent);display:flex;align-items:center;justify-content:center;font-size:15px;z-index:40;pointer-events:none}
</style>
