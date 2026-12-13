<script>
  import { untrack } from 'svelte'
  import { call, loaderLabel, fmtSize } from './lib.js'
  import { say, setBar, shell } from './store.svelte.js'
  import Confirm from './Confirm.svelte'

  let { pack = null, packs = [], onhome } = $props()

  const PAGE = 20
  // Home can ask for the Modpacks tab straight away (the New pack form does).
  let type = $state(shell.browseType || 'mod')
  shell.browseType = ''
  let match = $state(true)
  let query = $state('')
  let sort = $state('relevance')
  let page = $state(0)
  let hits = $state([])
  let total = $state(0)
  let have = $state([])
  let busy = $state(false)
  let working = $state({})
  let asking = $state(null) // { hit, plan } while the list of what will be installed is shown
  let error = $state('')
  let timer
  let seq = 0
  let top

  const types = [['mod', 'Mods'], ['resourcepack', 'Resource packs'], ['shaderpack', 'Shaders'], ['modpack', 'Modpacks']]
  const apiType = { mod: 'mod', resourcepack: 'resourcepack', shaderpack: 'shader', modpack: 'modpack' }
  const sorts = [['relevance', 'Relevance'], ['downloads', 'Downloads'], ['follows', 'Follows'], ['newest', 'Newest'], ['updated', 'Updated']]
  const packs_ = $derived(type === 'modpack')
  const noMods = $derived(type === 'mod' && pack?.loader === 'vanilla')
  const pages = $derived(Math.max(1, Math.min(500, Math.ceil(total / PAGE))))
  // A window of page numbers around the current page.
  const nums = $derived.by(() => {
    const from = Math.max(0, Math.min(page - 2, pages - 5))
    return Array.from({ length: Math.min(5, pages) }, (_, i) => from + i)
  })

  async function search() {
    const mine = ++seq
    busy = true
    try {
      const filter = match && pack && type !== 'modpack'
      const r = await call('search_mods', {
        query, projectType: apiType[type], sort, page,
        loader: filter && type === 'mod' && pack.loader !== 'vanilla' ? pack.loader : null,
        mcVersion: filter ? pack.mc_version : null
      })
      if (mine !== seq) return
      hits = r?.hits ?? []
      total = r?.total ?? 0
      error = ''
    } catch (e) { if (mine === seq) error = String(e) }
    if (mine === seq) busy = false
  }
  async function refreshHave() {
    have = pack ? await call('installed_projects', { id: pack.id }).catch(() => []) : []
  }
  // Changing the type, filter or sort starts again from page one. Typing waits 300ms so Modrinth is not hit on every key.
  // search() reads `page`, so it runs untracked. Otherwise every page change would trigger this and jump back to page one.
  $effect(() => { type; match; sort; untrack(() => { page = 0; search(); refreshHave() }) })
  function typed() { clearTimeout(timer); timer = setTimeout(() => { page = 0; search() }, 300) }
  function goto(n) { page = Math.max(0, Math.min(pages - 1, n)); search(); top?.scrollIntoView({ block: 'start' }) }
  $effect(() => { setBar('browse', {}) })

  // A mod that needs other mods shows the whole list first. One that needs nothing installs straight away.
  async function install(h) {
    if (type === 'modpack') return getPack(h)
    working[h.project_id] = true
    try {
      const plan = await call('plan_install', { id: pack.id, project: h.project_id, kind: type })
      if (plan.length > 1) { asking = { hit: h, plan }; working[h.project_id] = false; return }
    } catch (e) { say(String(e), true); working[h.project_id] = false; return }
    await go(h)
  }
  // A modpack becomes a brand new pack. Berger downloads its mods in the background, like any new pack.
  async function getPack(h) {
    working[h.project_id] = true
    try {
      const p = await call('install_modrinth_pack', { project: h.project_id })
      say(`Making ${p.name}. Its mods are downloading in the background.`)
      onhome?.()
    } catch (e) { say(String(e), true) }
    working[h.project_id] = false
  }
  async function go(h) {
    asking = null
    working[h.project_id] = true
    try {
      const added = await call('install_project', { id: pack.id, project: h.project_id, kind: type })
      const extra = added.length - 1
      say(added.length ? `Installed ${h.title}${extra > 0 ? ` and ${extra} required ${extra === 1 ? 'mod' : 'mods'}` : ''} in ${pack.name}` : `${h.title} is already in ${pack.name}`)
      await refreshHave()
    } catch (e) { say(String(e), true) }
    working[h.project_id] = false
  }
  const fmt = (n) => (n >= 1e6 ? (n / 1e6).toFixed(1) + 'M' : n >= 1e3 ? Math.round(n / 1e3) + 'k' : String(n))
  const num = (n) => n.toLocaleString()
</script>

<section class="page flush">
  <div bind:this={top} class="ttl">
    <h1>Browse</h1>
    <div class="tabs">{#each types as [k, label]}<button class:on={type === k} onclick={() => (type = k)}>{label}</button>{/each}</div>
  </div>

  {#if !pack && !packs_}
    <div class="card empty">
      <div style="font-weight:500;font-size:15px">Make a pack first</div>
      <div class="muted">Mods install into a pack so each one keeps its own set.</div>
      <button class="btn primary lg" onclick={onhome}>Go to Home</button>
    </div>
  {:else}
    <div class="fb">
      <label class="find"><span class="sr">Search Modrinth</span>
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true"><circle cx="11" cy="11" r="7" /><path d="M20 20l-4-4" /></svg>
        <input placeholder="Search Modrinth" bind:value={query} oninput={typed} />
      </label>
      {#if pack && !packs_}<button class="chip" class:on={match} aria-pressed={match} onclick={() => (match = !match)}>Works with {loaderLabel[pack.loader]} {pack.mc_version}</button>{/if}
      <div class="sort" role="group" aria-label="Sort by">
        <span class="kicker">Sort</span>
        {#each sorts as [k, t]}<button class:on={sort === k} aria-pressed={sort === k} onclick={() => (sort = k)}>{t}</button>{/each}
      </div>
    </div>

    {#if packs_}<div class="muted" style="font-size:13px;margin:-4px 0 12px">A modpack becomes its own new pack, with the right game version and loader already set. Your other packs are not touched.</div>{/if}
    {#if noMods}<div class="err">This is a Vanilla pack, so mods will not run. Make a Fabric or Quilt pack to use mods.</div>{/if}
    {#if error}<div class="err">{error}</div>{/if}

    <div class="panel list" class:dim={busy}>
      <div class="rh kicker"><span></span><span>Project</span><span class="r">Downloads</span><span></span></div>
      {#each hits as h (h.project_id)}
        {@const isIn = !packs_ && have.includes(h.project_id)}
        <div class="row">
          {#if h.icon_url}<img src={h.icon_url} alt="" width="40" height="40" />{:else}<div class="ph mono">{h.title[0]}</div>{/if}
          <div class="tx">
            <div class="t1"><span class="tt">{h.title}</span> <span class="meta">by {h.author}</span></div>
            <div class="meta ds">{h.description}</div>
          </div>
          <span class="r tnum dl">{fmt(h.downloads)}</span>
          <button class="btn" disabled={isIn || working[h.project_id] || (noMods && !packs_)} onclick={() => install(h)}>
            {isIn ? 'Installed' : working[h.project_id] ? (packs_ ? 'Getting...' : 'Installing...') : packs_ ? 'Get pack' : 'Install'}
          </button>
        </div>
      {/each}
      {#if !busy && hits.length === 0 && !error}<div class="meta" style="padding:16px">No results. Try another word, or turn off the filter above.</div>{/if}
    </div>

    {#if total > PAGE}
      <nav class="pager" aria-label="Pages">
        <span class="meta tnum">{num(page * PAGE + 1)} to {num(Math.min(total, (page + 1) * PAGE))} of {num(total)}</span>
        <div class="pn">
          <button class="btn" disabled={page === 0} onclick={() => goto(page - 1)}>Previous</button>
          {#each nums as n}<button class="btn tnum" class:on={n === page} aria-current={n === page ? 'page' : undefined} onclick={() => goto(n)}>{n + 1}</button>{/each}
          <button class="btn" disabled={page >= pages - 1} onclick={() => goto(page + 1)}>Next</button>
        </div>
      </nav>
    {/if}
  {/if}
</section>

{#if asking}
  {@const need = asking.plan.filter((p) => p.dependency)}
  <Confirm title="Install {asking.hit.title} and {need.length} required {need.length === 1 ? 'mod' : 'mods'}?" confirmLabel="Install {asking.plan.length}" oncancel={() => (asking = null)} onconfirm={() => go(asking.hit)}>
    <p style="margin:0"><b>{asking.hit.title}</b> does not work without {need.length === 1 ? 'another mod' : 'other mods'}. All of them go into <b>{pack.name}</b>:</p>
    <ul class="plain deps">
      {#each asking.plan as p (p.project_id)}
        <li><span>{p.title} <span class="muted tnum">{p.version_number}</span>{#if p.dependency} <span class="chip">Required</span>{/if}</span><span class="muted tnum">{fmtSize(p.size)}</span></li>
      {/each}
    </ul>
  </Confirm>
{/if}

<style>
  .page.flush{padding-top:0;gap:0}
  .ttl{display:flex;align-items:flex-end;justify-content:space-between;gap:24px;padding:20px 0 12px}
  .ttl .tabs{border:0}
  .fb{position:sticky;top:0;z-index:5;height:44px;flex-shrink:0;display:flex;align-items:center;gap:12px;margin:0 -32px 16px;padding:0 32px;background:var(--bg-base);border-top:1px solid var(--line);border-bottom:1px solid var(--line)}
  .find{display:flex;align-items:center;gap:8px;height:28px;flex:1;min-width:0;max-width:320px;padding:0 8px;background:var(--bg-input);border:1px solid var(--line-strong);border-radius:var(--r-ctl);color:var(--text-3)}
  .find:focus-within{outline:2px solid var(--accent-ring);outline-offset:2px}
  .find input{flex:1;min-width:0;width:0;border:0;background:none;height:100%;outline:0;color:var(--text-1);cursor:text}
  .sr{position:absolute;width:1px;height:1px;overflow:hidden;clip:rect(0 0 0 0)}
  .sort{margin-left:auto;display:flex;align-items:center;gap:12px}
  .sort button{background:none;border:0;padding:0;height:26px;color:var(--text-2);border-bottom:2px solid transparent}
  .sort button:hover{color:var(--text-1)}
  .sort button.on{color:var(--text-1);border-bottom-color:var(--accent)}
  .list{overflow:hidden;transition:opacity var(--t-hover) var(--ease)}
  .list.dim{opacity:.6}
  .rh,.row{display:grid;grid-template-columns:40px minmax(0,1fr) 72px 96px;gap:16px;align-items:center;padding:0 16px}
  .rh{height:32px;border-bottom:1px solid var(--line)}
  .row{height:60px;border-bottom:1px solid var(--line-faint)}
  .row:last-child{border-bottom:0}
  .row:hover{background:var(--bg-hover)}
  .r{text-align:right}
  .tx{min-width:0}
  .t1{white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
  .tt{font-size:15px;font-weight:500}
  .ds{white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
  .dl{color:var(--text-1)}
  img,.ph{width:40px;height:40px;border-radius:var(--r-panel);border:1px solid var(--line);object-fit:cover}
  .ph{display:flex;align-items:center;justify-content:center;color:var(--text-2);background:var(--bg-sidebar)}
  .pager{display:flex;justify-content:space-between;align-items:center;padding:16px 0 0}
  .pn{display:flex;gap:4px}
  .pn .btn{min-width:28px;padding:0 8px}
  .empty{padding:24px;display:flex;flex-direction:column;align-items:flex-start;gap:12px}
.deps{display:flex;flex-direction:column;list-style:none;padding:0}.deps li{display:flex;justify-content:space-between;gap:12px;padding:4px 0;border-bottom:1px solid var(--line-faint)}
</style>
