<script>
  import { call, listen, loaderLabel, fmtSize } from './lib.js'
  import { say, setBar } from './store.svelte.js'
  import UpgradeRun from './UpgradeRun.svelte'
  import Confirm from './Confirm.svelte'
  import { newer, needsLook, worst, verdictDot, levelDot, verdictLabel, levelLabel } from './upgrade.js'
  let { pack, onback, onopen } = $props()

  let versions = $state([])
  let target = $state('')
  let plan = $state(null)
  let options = $state({ add: [], allow_beta: [], pick: {} })
  let busy = $state(false)
  let progress = $state('')
  let error = $state('')
  let checked = $state(false)
  let chip = $state('look')
  let open = $state({ mods: true })
  let row = $state('')
  let exporting = $state(false)
  let confirming = $state(false)
  let testFirst = $state(false)
  let run = $state(null) // { target, options, test } while an upgrade is shown
  let left = $state([]) // unfinished upgrades of this pack
  let deleteTarget = $state(null)
  let deleting = $state(false)
  let seq = 0

  const sections = [
    ['mods', 'Mods'], ['resource_packs', 'Resource packs'], ['shaders', 'Shaders'], ['worlds', 'Worlds'], ['servers', 'Server list'], ['settings', 'Settings']
  ]
  const chips = [['look', 'To review'], ['all', 'All'], ['ready', 'Ready'], ['replaced', 'Replaced'], ['beta', 'Beta only'], ['no_target', 'No target'], ['added', 'Added'], ['unchanged', 'Bundled']]

  // Counts never depend on which chip is chosen. "All" is every row, including added and bundled ones.
  const mods = $derived(plan?.mods ?? [])
  const countOf = (k) => (k === 'all' ? mods.length : k === 'look' ? mods.filter(needsLook).length : mods.filter((m) => m.verdict === k).length)
  const shown = $derived(mods.filter((m) => (chip === 'all' ? true : chip === 'look' ? needsLook(m) : m.verdict === chip)))

  async function load() {
    const mine = ++seq
    busy = true
    progress = ''
    try {
      const p = await call('upgrade_preview', { id: pack.id, target, options: $state.snapshot(options) })
      if (mine !== seq) return
      plan = p
      error = ''
      if (chip === 'look' && !p.mods.some(needsLook)) chip = 'all'
    } catch (e) {
      if (mine === seq) error = String(e)
    }
    if (mine === seq) busy = false
  }
  function pickTarget() {
    options = { add: [], allow_beta: [], pick: {} }
    row = ''
    load()
  }
  async function init() {
    try {
      versions = (await call('mc_versions')).filter((v) => newer(v, pack.mc_version))
      if (!versions.length) { checked = true; return }
      target = versions[0]
      await load()
    } catch (e) { error = String(e) }
    checked = true
  }
  init()
  const findLeft = () => call('upgrade_incomplete').then((l) => (left = (l ?? []).filter((i) => i.source_id === pack.id))).catch(() => {})
  findLeft()

  function begin() {
    confirming = false
    run = { target, options: $state.snapshot(options), test: testFirst }
  }
  function resume(i) {
    run = { target: i.target, options: { add: [], allow_beta: [], pick: {} }, test: false }
  }
  async function removeLeft() {
    deleting = true
    try {
      await call('upgrade_rollback', { newId: deleteTarget.new_id })
      say(`Deleted ${deleteTarget.name}. ${pack.name} was not touched.`)
      deleteTarget = null
      await findLeft()
    } catch (e) { say(String(e), true); deleteTarget = null }
    deleting = false
  }
  function leave(deleted) {
    run = null
    findLeft()
    if (deleted) load()
  }

  // Choices the person makes in a drawer change the options and run the same read-only preview again.
  const addMod = (slug) => { if (!options.add.includes(slug)) { options.add = [...options.add, slug]; load() } }
  const allowBeta = (file) => { if (!options.allow_beta.includes(file)) { options.allow_beta = [...options.allow_beta, file]; load() } }
  const pickAlt = (file, id) => { options.pick = { ...options.pick, [file]: id }; load() }

  async function exportPlan() {
    exporting = true
    try { say('Plan saved to ' + (await call('export_upgrade_plan', { plan: $state.snapshot(plan) }))) } catch (e) { say(String(e), true) }
    exporting = false
  }

  $effect(() => {
    let un
    listen('upgrade-progress', (p) => { if (p.id === pack.id) progress = p.message }).then((u) => (un = u))
    return () => un?.()
  })
  $effect(() => { setBar('upgrade', {}) })

  const summaryText = (k, s) => {
    if (!plan) return ''
    if (k === 'mods') return `${s.ready} ready · ${s.replaced} replaced · ${s.beta} beta only · ${s.no_target} no target${s.added ? ` · ${s.added} added` : ''}`
    const list = plan[k]
    if (!list.length) return 'None in this pack'
    const bad = list.filter((r) => r.level !== 'ready').length
    return bad ? `${list.length} ${list.length === 1 ? 'item' : 'items'} · ${bad} to review` : `${list.length} ${list.length === 1 ? 'item' : 'items'} · all ready`
  }
  const dotFor = (k) => (k === 'mods' ? (plan.summary.no_target || plan.summary.beta ? 'warn' : '') : levelDot[worst(plan[k].map((r) => r.level))])
  const toggle = (k) => (open[k] = !open[k])
  const rowId = (k, i) => `${k}-${i}`
</script>

{#if run}
  <UpgradeRun {pack} start={run} onexit={leave} {onopen} />
{:else}
<section class="page flush" aria-busy={busy}>
  <div class="ttl">
    <div>
      <h1>Upgrade Center</h1>
      <div class="meta tnum" style="margin-top:4px">{pack.name} · {loaderLabel[pack.loader]} {pack.mc_version}</div>
    </div>
    <label class="meta tg">Target version
      <select class="in tnum" bind:value={target} onchange={pickTarget} disabled={!versions.length} aria-label="Target version">{#each versions as v}<option>{v}</option>{/each}</select>
    </label>
  </div>

  <div class="panel can" role="status" aria-label="Can this pack upgrade">
    {#if versions.length}
      <span class="sdot ok"></span><span><b>You can upgrade.</b> {pack.name} is on {pack.mc_version}. {versions[0]} is the newest version Berger can move it to.</span>
    {:else if checked}
      <span class="sdot"></span><span><b>Nothing to upgrade to.</b> {pack.name} is already on the newest version ({pack.mc_version}).</span>
    {:else}
      <span class="sdot"></span><span>Checking for newer versions...</span>
    {/if}
  </div>

  {#each left as i (i.new_id)}
    <div class="panel unfinished" role="group" aria-label="Unfinished upgrade">
      <div>
        <div><b>{i.name}</b> was not finished <span class="chip warn">incomplete</span></div>
        <div class="meta">It stopped at {i.stage}: {i.message} {pack.name} was not changed.</div>
      </div>
      <span class="grow"></span>
      <button class="btn bad" onclick={() => (deleteTarget = i)}>Delete {i.name}</button>
      <button class="btn primary" onclick={() => resume(i)}>Resume</button>
    </div>
  {/each}

  {#if error}<div class="err" role="alert">{error}</div>{/if}
  <div class="meta" role="status" aria-live="polite">{#if busy}{progress || 'Checking the pack...'}{/if}</div>

  {#if plan}
    {@const s = plan.summary}
    {@const good = s.ready + s.replaced}
    <div class="panel head" class:stale={busy}>
      <div class="score"><span class="hero tnum">{plan.readiness}</span><span class="kicker">Readiness</span></div>
      <div class="mid">
        <div class="meta tnum"><b>{good}</b> of {s.mods} mods ready for {plan.target.mc_version}</div>
        <div class="segbar" role="img" aria-label="{s.ready} ready, {s.replaced} replaced, {s.beta} beta only, {s.no_target} with no target">
          <i style="flex:{s.ready};background:var(--accent)"></i><i style="flex:{s.replaced};background:var(--info)"></i><i style="flex:{s.beta};background:var(--warn)"></i><i style="flex:{s.no_target};background:var(--bad)"></i>
        </div>
      </div>
      <dl class="counts">
        <div><dt class="kicker">Ready</dt><dd class="tnum">{s.ready}</dd></div>
        <div><dt class="kicker">Replaced</dt><dd class="tnum">{s.replaced}</dd></div>
        <div><dt class="kicker">No target</dt><dd class="tnum">{s.no_target}</dd></div>
        <div><dt class="kicker">Affected servers</dt><dd class="tnum">{s.affected_servers}</dd></div>
      </dl>
    </div>

    <div class="meta tnum">Nothing has been changed. The upgraded pack would be a new pack called <b>{plan.target.new_name}</b>, and <b>{plan.source.name}</b> stays exactly as it is.</div>
    {#each plan.notes as n}<div class="meta note">{n}</div>{/each}

    <div class="panel matrix" class:stale={busy}>
      {#each sections as [k, name]}
        <div class="sec2">
          <button class="shead" aria-expanded={!!open[k]} aria-controls="sec-{k}" onclick={() => toggle(k)}>
            <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" style="transform:rotate({open[k] ? 90 : 0}deg);transition:transform var(--t-drawer) var(--ease)"><path d="M9 5l7 7-7 7" /></svg>
            <span class="sn">{name}</span>
            <i class="sdot {dotFor(k)}" aria-hidden="true"></i>
            <span class="meta tnum">{summaryText(k, s)}</span>
          </button>
          {#if open[k]}
            <div class="drawer" id="sec-{k}">
              {#if k === 'mods'}
                <div class="tabsx" role="group" aria-label="Filter mods">
                  {#each chips as [c, text]}
                    <button class="chip tnum" class:on={chip === c} aria-pressed={chip === c} onclick={() => (chip = c)}>{text} {countOf(c)}</button>
                  {/each}
                </div>
                {#if s.mods === 0}
                  <div class="meta pad">This pack has no mods yet.</div>
                {:else if shown.length === 0}
                  <div class="meta pad">Nothing here.</div>
                {:else}
                  <div class="th kicker"><span>Mod</span><span>Change</span><span>Status</span></div>
                  {#each shown as m, i (rowId(m.file + m.title, i))}
                    {@const id = rowId('m', m.file + m.title)}
                    <button class="tl" class:nest={m.nested_in} aria-expanded={row === id} aria-controls="d-{i}" onclick={() => (row = row === id ? '' : id)}>
                      <span class="nm">{m.title}{#if !m.enabled}<span class="chip">Off</span>{/if}</span>
                      <span class="mono meta">{m.from ?? ''}{m.from && m.to ? ' → ' : ''}{m.to?.version_number ?? (m.from ? '' : '')}</span>
                      <span class="tag"><i class="sdot {verdictDot[m.verdict]}"></i>{verdictLabel[m.verdict]}</span>
                    </button>
                    {#if row === id}
                      <div class="inline" id="d-{i}">
                        <p>{m.reason}</p>
                        {#if m.file}<div class="mono meta">{m.file}{#if m.to} → {m.to.file_name} · {fmtSize(m.to.size)}{/if}</div>{/if}
                        {#if m.needed_by.length}<div class="meta">Needed by {m.needed_by.join(', ')}.</div>{/if}
                        {#each m.notes as n}<div class="meta">{n}</div>{/each}
                        {#if m.verdict === 'beta'}
                          <div class="acts"><button class="btn" onclick={() => allowBeta(m.file)}>Allow this beta</button><span class="meta">Only for this mod. Nothing else changes.</span></div>
                        {/if}
                        {#if m.verdict === 'no_target' && m.alternatives.length}
                          <div class="kicker" style="margin-top:4px">Alternatives, most downloaded first. Berger never picks one for you.</div>
                          {#each m.alternatives as a}
                            <div class="alt"><span>{a.title}</span><span class="meta tnum">{a.downloads.toLocaleString()} downloads</span><button class="btn" onclick={() => pickAlt(m.file, a.project_id)}>Use {a.title}</button></div>
                          {/each}
                        {:else if m.verdict === 'no_target' && !m.blocked_by && m.project_id}
                          <div class="meta">No alternatives with a build for {plan.target.mc_version} were found.</div>
                        {/if}
                      </div>
                    {/if}
                  {/each}
                {/if}
              {:else if k === 'servers'}
                {#if !plan.servers.length}
                  <div class="meta pad">No saved servers.</div>
                {:else}
                  <div class="th kicker"><span>Server</span><span>Reports</span><span>Status</span></div>
                  {#each plan.servers as r, i}
                    {@const id = rowId('s', r.name + i)}
                    <button class="tl" aria-expanded={row === id} aria-controls="d-s{i}" onclick={() => (row = row === id ? '' : id)}>
                      <span class="nm">{r.name}<span class="meta mono">{r.address}</span></span>
                      <span class="mono meta">{r.reports ?? 'No answer'}</span>
                      <span class="tag"><i class="sdot {levelDot[r.level]}"></i>{levelLabel[r.level]}</span>
                    </button>
                    {#if row === id}<div class="inline" id="d-s{i}"><p>{r.reason}</p></div>{/if}
                  {/each}
                  <div class="meta pad">Servers are asked once each, with a 2 second limit. This can be turned off in Settings.</div>
                {/if}
              {:else}
                {#if !plan[k].length}
                  <div class="meta pad">None in this pack.</div>
                {:else}
                  <div class="th kicker"><span>Name</span><span>Size</span><span>Status</span></div>
                  {#each plan[k] as r, i}
                    {@const id = rowId(k, r.name + i)}
                    <button class="tl" aria-expanded={row === id} aria-controls="d-{k}{i}" onclick={() => (row = row === id ? '' : id)}>
                      <span class="nm">{r.name}</span>
                      <span class="mono meta tnum">{r.size ? fmtSize(r.size) : ''}</span>
                      <span class="tag"><i class="sdot {levelDot[r.level]}"></i>{levelLabel[r.level]}</span>
                    </button>
                    {#if row === id}
                      <div class="inline" id="d-{k}{i}">
                        <p>{r.reason}</p>
                        {#each r.details as d}<div class="meta">{d}</div>{/each}
                        {#if r.action?.kind === 'add_mod'}<div class="acts"><button class="btn" onclick={() => addMod(r.action.target)}>{r.action.label}</button><span class="meta">Adds it to the plan only. Nothing is installed yet.</span></div>{/if}
                      </div>
                    {/if}
                  {/each}
                {/if}
              {/if}
            </div>
          {/if}
        </div>
      {/each}
    </div>
  {/if}

  <div class="actions">
    <button class="btn" onclick={onback}>Cancel</button>
    <span class="grow"></span>
    <button class="btn" disabled={!plan || busy || exporting} onclick={exportPlan} title="Saves upgrade-plan.md and upgrade-plan.json next to Berger's other exports. Your pack is not touched.">Export Plan</button>
    <button class="btn primary lg" disabled={!plan || busy || !plan.target.loader_ok} onclick={() => (confirming = true)}>Upgrade to {plan?.target.mc_version ?? target}</button>
  </div>
</section>

{#if confirming && plan}
  <Confirm title="Create {plan.target.new_name}?" confirmLabel="Upgrade to {plan.target.mc_version}" oncancel={() => (confirming = false)} onconfirm={begin}>
    {@const sm = plan.summary}
    <p style="margin:0">Berger will build <b>{plan.target.new_name}</b> as a new pack. <b>{plan.source.name}</b> is only read and stays exactly as it is.</p>
    <ul class="plain">
      <li>{sm.ready + sm.replaced + sm.added} mods are downloaded and checked against their checksums.</li>
      {#if sm.beta + sm.no_target}<li>{sm.beta + sm.no_target} mods have no usable build and are left out. The report lists each one.</li>{/if}
      <li>{plan.worlds.length ? `${plan.worlds.length} ${plan.worlds.length === 1 ? 'world is' : 'worlds are'} fully backed up and checked before any of ${plan.worlds.length === 1 ? 'it is' : 'them are'} copied.` : 'There are no worlds to copy.'}</li>
      <li>Resource packs, shaders, config, server list and options are copied.</li>
    </ul>
    <label class="chk"><input type="checkbox" bind:checked={testFirst} /> Test launch for up to 120 seconds when it finishes</label>
    <span class="meta">You can cancel any time. A stopped upgrade can be resumed or deleted.</span>
  </Confirm>
{/if}

{#if deleteTarget}
  <Confirm title="Delete the unfinished pack?" confirmLabel="Delete {deleteTarget.name}" danger busy={deleting} oncancel={() => (deleteTarget = null)} onconfirm={removeLeft}>
    <p style="margin:0">This deletes <b>{deleteTarget.name}</b> and the world backup Berger made for it. {pack.name} is not touched.</p>
    <p style="margin:0">This cannot be undone.</p>
  </Confirm>
{/if}
{/if}

<style>
  .page.flush{padding-bottom:0;gap:16px}
  .ttl{display:flex;justify-content:space-between;align-items:flex-end}
  .tg{display:flex;align-items:center;gap:8px}
  .head{display:grid;grid-template-columns:auto minmax(0,1fr) auto;gap:32px;align-items:center;padding:20px 24px}
  .score{display:flex;flex-direction:column;gap:2px;min-width:96px}
  .hero{font-size:32px;line-height:36px;font-weight:500;letter-spacing:-.02em}
  .mid{display:flex;flex-direction:column;gap:8px}
  .segbar{display:flex;height:6px;gap:2px}
  .segbar i{display:block;border-radius:1px;min-width:0}
  .counts{display:flex;gap:32px;margin:0}
  .counts dd{margin:0;font-size:20px;line-height:28px}
  .counts dt{margin:0}
  @media (max-width:1100px){.head{gap:20px;padding:20px}.counts{gap:20px}}
  .stale{opacity:.6}
  .note{margin-top:-8px}
  .matrix{overflow:hidden}
  .sec2{border-bottom:1px solid var(--line-faint)}
  .sec2:last-child{border-bottom:0}
  .shead{display:flex;align-items:center;gap:12px;width:100%;height:44px;padding:0 16px;background:none;border:0;text-align:left}
  .shead:hover{background:var(--bg-hover)}
  .sn{font-size:15px;font-weight:500;min-width:120px}
  .tabsx{display:flex;gap:8px;margin-bottom:8px;flex-wrap:wrap}
  .pad{padding:8px 4px}
  .th,.tl{display:grid;grid-template-columns:minmax(0,3fr) minmax(0,2fr) 130px;gap:16px;padding:0 4px;align-items:center;width:100%;text-align:left}
  .th{height:28px;border-bottom:1px solid var(--line)}
  .tl{height:32px;border:0;border-bottom:1px solid var(--line-faint);background:none;font-size:13px;color:var(--text-1)}
  .tl:hover{background:var(--bg-hover)}
  .tl.nest .nm{padding-left:16px;color:var(--text-2)}
  .nm{display:flex;align-items:center;gap:8px;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
  .tag{display:inline-flex;align-items:center;gap:8px;font-size:12px}
  .inline{padding:8px 4px 12px 16px;display:flex;flex-direction:column;gap:6px;border-bottom:1px solid var(--line-faint);font-size:13px}
  .inline p{margin:0}
  .acts{display:flex;align-items:center;gap:12px}
  .alt{display:grid;grid-template-columns:minmax(0,1fr) 160px 200px;gap:16px;align-items:center;font-size:13px}
  .alt .btn{justify-self:end}
  .actions{position:sticky;bottom:0;margin:auto -32px 0;padding:12px 32px;display:flex;align-items:center;gap:8px;background:var(--bg-base);border-top:1px solid var(--line)}
  .grow{flex:1}
  .unfinished{display:flex;align-items:center;gap:12px;padding:12px 16px;font-size:13px}
  .plain{margin:0;padding-left:20px;display:flex;flex-direction:column;gap:4px}
  .chk{display:flex;align-items:center;gap:8px;color:var(--text-1)}
  .can{display:flex;align-items:center;gap:10px;padding:10px 14px;margin:0 0 12px}
</style>
