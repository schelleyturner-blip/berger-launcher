<script>
  import Confirm from './Confirm.svelte'
  import { call, onDrop, loaderLabel, kinds, fmtSize, fmtTime, trustMeta, trustText } from './lib.js'
  import { installs, games, say, play, ui, setBar, activeAccount, stopGame } from './store.svelte.js'
  import Cover from './Cover.svelte'
  import Mascot from './Mascot.svelte'
  import PackEdit from './PackEdit.svelte'
  import Toggle from './Toggle.svelte'
  import Audit from './Audit.svelte'
  import FrameCost from './FrameCost.svelte'
  import Memory from './Memory.svelte'
  import Jvm from './Jvm.svelte'
  import JavaPick from './JavaPick.svelte'
  import Backups from './Backups.svelte'
  import Logs from './Logs.svelte'
  import Files from './Files.svelte'
  import Servers from './Servers.svelte'
  import Health from './Health.svelte'
  import ShareDialog from './ShareDialog.svelte'
  import Faster from './Faster.svelte'
  import Deps from './Deps.svelte'
  import ModpackUpdate from './ModpackUpdate.svelte'
  import PackStats from './PackStats.svelte'
  import Icon from './Icon.svelte'

  let { pack, onbrowse, onupgrade, onaccount, onopen, onrefresh, ondeleted, ontimeline } = $props()
  let shareOpen = $state(false)

  let tab = $state('mod')
  let fasterOpen = $state(false)
  let depsOpen = $state(false)
  // Berger can ask this page to open on a tab, for example the log after a crash.
  $effect(() => { if (ui.packTab) { tab = ui.packTab; ui.packTab = null } })
  let items = $state([])
  let records = $state([])
  let updates = $state([])
  let over = $state(false)
  let armed = $state('')
  let glob = $state(null)
  let sys = $state({ total_memory_mb: 16384 })
  let rec = $state(null)
  // svelte-ignore state_referenced_locally
  let ov = $state({ ...pack.overrides })
  // svelte-ignore state_referenced_locally
  let tags = $state([...(pack.tags ?? [])])
  let tagText = $state('')
  let openVersions = $state('')
  let versions = $state([])
  let log = $state('')
  let busy = $state(false)

  const prog = $derived(installs[pack.id])
  // When a download ends, the guy gets a moment to finish the burger before the panel goes away.
  let finishing = $state(false)
  let wasRunning = false
  $effect(() => {
    const running = prog?.state === 'running'
    if (wasRunning && prog?.state === 'done') {
      finishing = true
      const t = setTimeout(() => (finishing = false), 2200)
      wasRunning = running
      return () => clearTimeout(t)
    }
    wasRunning = running
  })
  const pct = $derived(prog && prog.total ? Math.round((prog.done / prog.total) * 100) : 0)
  const running = $derived(games.running[pack.id])
  const ready = $derived(pack.ready || prog?.state === 'done')
  const tabs = [...kinds, ['backups', 'Backups'], ['files', 'Files'], ['logs', 'Logs'], ['health', 'Health'], ['settings', 'Settings']]
  let deleting = $state(false)
  let deleteBusy = $state(false)
  async function deleteIt() {
    deleteBusy = true
    try {
      await call('delete_instance', { id: pack.id })
      deleting = false
      say(`${pack.name} was deleted.`)
      ondeleted?.()
    } catch (e) { say(String(e), true) }
    deleteBusy = false
  }
  const content = ['mod', 'resourcepack', 'shaderpack', 'world']
  const empty = { mod: 'No mods yet.', resourcepack: 'No resource packs yet.', shaderpack: 'No shader packs yet.', world: 'No worlds yet.' }
  // Worlds and saved servers for the Worlds tab, so each can be opened straight from here.
  let places = $state(null)
  const worldNames = $derived(new Set((places?.worlds ?? []).map((w) => w.name)))
  const playHint = $derived(places?.unsupported || (!ready ? 'Download this pack first.' : running ? 'Already running.' : ''))
  const jump = (kind, name) => play(pack, onaccount, { kind, name })
  const known = $derived(Object.fromEntries(records.map((r) => [r.file, r])))

  // Jar Audit: the dots, the notice and the drawer all read from one report.
  let report = $state(null)
  let auditOpen = $state(false)
  let auditBusy = $state(false)
  let auditFocus = $state(null)
  let auditRun = 0
  let frameOpen = $state(false)
  const trust = $derived(Object.fromEntries((report?.entries ?? []).map((e) => [e.name, e])))
  const toReview = $derived((report?.entries ?? []).filter((e) => e.trust === 'flagged' && e.enabled))

  async function audit(refresh = false) {
    const run = ++auditRun
    auditBusy = true
    try {
      const r = await call('audit_mods', { id: pack.id, refresh })
      if (run === auditRun) report = r
    } catch (e) { if (run === auditRun) say(String(e), true) }
    if (run === auditRun) auditBusy = false
  }
  function openAudit(focus) {
    auditOpen = true
    auditFocus = focus ? { ...focus } : null
    if (!report) audit()
  }

  async function load() {
    if (!content.includes(tab)) return
    try {
      items = await call('list_content', { id: pack.id, kind: tab })
      records = (await call('installed_icons', { id: pack.id })) ?? []
    } catch (e) { say(String(e), true) }
    // The audit follows the mods folder. It never blocks the list from showing.
    if (tab === 'mod') audit()
    if (tab === 'world') places = (await call('list_places', { id: pack.id }).catch(() => null)) ?? null
  }
  $effect(() => { tab; load() })

  async function init() {
    glob = await call('get_settings')
    sys = await call('system_info')
    rec = await call('recommended_memory', { id: pack.id })
    if (pack.ready) updates = (await call('check_updates', { id: pack.id }).catch(() => [])) ?? []
  }
  init()

  // Files dragged onto the window go into this pack, sorted by what they are.
  $effect(() => {
    let off
    onDrop(async (e) => {
      if (ui.coverDrop || ui.frameDrop) return
      if (e.type === 'enter' || e.type === 'over') over = true
      else if (e.type === 'leave') over = false
      else if (e.type === 'drop') {
        over = false
        if (!e.paths?.length) return
        try {
          const res = await call('add_files', { id: pack.id, paths: e.paths })
          const ok = res.filter((r) => r.ok)
          const bad = res.filter((r) => !r.ok)
          if (ok.length && content.includes(ok[0].kind)) { tab = ok[0].kind; await load() }
          say(bad.length ? `${bad[0].name}: ${bad[0].message}` : `Added ${ok.length} ${ok.length === 1 ? 'file' : 'files'} to ${pack.name}`, bad.length > 0)
        } catch (err) { say(String(err), true) }
      }
    }).then((f) => (off = f))
    return () => off?.()
  })

  async function toggle(it) {
    try { await call('toggle_content', { id: pack.id, kind: tab, name: it.name }); await load() } catch (e) { say(String(e), true) }
  }
  async function del(it) {
    if (armed !== it.name) { armed = it.name; setTimeout(() => (armed = ''), 3000); return }
    armed = ''
    try { await call('remove_content', { id: pack.id, kind: tab, name: it.name }); await load() } catch (e) { say(String(e), true) }
  }

  // Updates and older versions
  async function applyVersion(versionId, title) {
    busy = true
    try {
      await call('install_version', { id: pack.id, versionId })
      say(`${title} updated.`)
      updates = updates.filter((u) => u.version_id !== versionId)
      openVersions = ''
      await load()
    } catch (e) { say(String(e), true) }
    busy = false
  }
  async function updateAll() {
    for (const u of [...updates]) await applyVersion(u.version_id, u.title)
  }
  async function showVersions(r) {
    if (openVersions === r.project_id) { openVersions = ''; return }
    openVersions = r.project_id
    versions = []
    log = ''
    versions = (await call('project_versions', { id: pack.id, project: r.project_id }).catch((e) => { say(String(e), true); return [] })) ?? []
  }
  async function changelog(v) {
    log = (await call('version_info', { versionId: v.id }).catch(() => null))?.changelog || 'No changelog.'
  }
  async function exportPack() {
    try { const p = await call('export_mrpack', { id: pack.id }); say('Saved a modpack file in the pack folder: ' + p.split(/[\\/]/).pop()); call('open_folder', { id: pack.id, sub: '' }) } catch (e) { say(String(e), true) }
  }

  // Tags
  async function saveTags(next) { tags = next; await call('set_tags', { id: pack.id, tags: next }).catch((e) => say(String(e), true)) }
  function addTag() { const t = tagText.trim(); tagText = ''; if (t) saveTags([...new Set([...tags, t.toLowerCase()])]) }

  // Per-pack overrides. A group is "custom" when its values are set.
  async function setOv(patch) {
    ov = { ...ov, ...patch }
    try { await call('save_overrides', { id: pack.id, overrides: $state.snapshot(ov) }) } catch (e) { say(String(e), true) }
  }
  // Copy another pack's settings onto this one.
  let others = $state([])
  let copyFrom = $state('')
  async function loadOthers() { others = ((await call('list_instances').catch(() => [])) ?? []).filter((p) => p.id !== pack.id) }
  $effect(() => { if (tab === 'settings') loadOthers() })
  async function copySettings() {
    if (!copyFrom) return
    const from = others.find((p) => p.id === copyFrom)
    try {
      await call('copy_pack_settings', { from: copyFrom, to: pack.id })
      ov = { ...(from?.overrides ?? {}) }
      say(`Copied ${from?.name ?? 'that pack'}'s settings to ${pack.name}.`)
      copyFrom = ''
    } catch (e) { say(String(e), true) }
  }
  const custom = { memory: () => ov.memory_mb != null, jvm: () => ov.jvm_preset != null, java: () => ov.java_path != null, window: () => ov.width != null }

  // Play is the one main action, so it lives in the top bar.
  $effect(() => {
    setBar('pack', {
      utility: [{ label: 'Share', icon: 'share', run: () => (shareOpen = true) }, { label: 'Audit mods', icon: 'audit', run: () => (auditOpen ? (auditOpen = false) : openAudit()) }, { label: 'Frame cost', icon: 'frame', run: () => (frameOpen = !frameOpen) }, { label: 'Upgrade to a new version', icon: 'upgrade', run: () => onupgrade(pack) }, { label: 'Export as .mrpack', icon: 'export', more: true, run: exportPack }],
      primary: running ? { label: 'Stop', run: () => stopGame(pack.id) } : { label: 'Play', disabled: !ready, run: () => play(pack, onaccount) }
    })
  })
</script>

{#if depsOpen}<Deps {pack} ondone={load} onclose={() => (depsOpen = false)} />{/if}
{#if fasterOpen}<Faster {pack} {ov} onsave={setOv} ondone={load} onclose={() => (fasterOpen = false)} />{/if}
{#if shareOpen}<ShareDialog {pack} onclose={() => (shareOpen = false)} />{/if}

<section class="page">
  <div style="display:flex;justify-content:space-between;align-items:flex-start;gap:16px">
    <div style="display:flex;gap:16px;align-items:flex-start;min-width:0">
      <div style="width:148px;flex-shrink:0"><Cover {pack} height={84} radius={4} /></div>
      <div style="min-width:0">
      <h1>{pack.name}</h1>
      <div class="mono muted" style="margin-top:6px;font-size:12px">{loaderLabel[pack.loader] ?? pack.loader} {pack.mc_version} · {fmtTime(pack.playtime_secs ?? 0)}{pack.shared_mods ? ` · shares mods "${pack.shared_mods}"` : ''}</div>
      <div class="tags">
        {#each tags as t}<span class="chip">{t} <button class="x" aria-label="Remove tag {t}" onclick={() => saveTags(tags.filter((x) => x !== t))}>×</button></span>{/each}
        <input class="tagin" placeholder="+ tag" aria-label="Add tag" bind:value={tagText} onkeydown={(e) => e.key === 'Enter' && addTag()} onblur={addTag} />
      </div>
      </div>
    </div>
    <div style="display:flex;gap:8px;flex-wrap:wrap;justify-content:flex-end">
      <button class="btn" onclick={() => onbrowse(pack)}>+ Add from Browse</button>
      <button class="btn" disabled={busy || running} onclick={() => (fasterOpen = true)} title="Checks memory, Java flags and performance mods for this pack">Make it faster</button>
      <button class="btn" onclick={() => call('open_folder', { id: pack.id })}>Open folder</button>
    </div>
  </div>

  <ModpackUpdate {pack} onopen={(p) => { onrefresh?.(); onopen?.(p) }} />
  <PackStats {pack} {ontimeline} />

  {#if prog?.state === 'running' || finishing}
    <div class="card status eatrow">
      <Mascot face={prog?.state === 'done' ? 'passed' : 'happy'} size={72} label="The Berger mascot while the game downloads" />
      <div class="eatinfo">
        {#if prog?.state === 'running'}
          <div style="display:flex;justify-content:space-between"><span>Downloading game files: {prog.stage}</span><span class="muted">{prog.done} of {prog.total}</span></div>
          <div class="bar"><i style="width:{pct}%"></i></div>
        {:else}<span>Game files are ready.</span>{/if}
      </div>
    </div>
  {:else if prog?.state === 'error'}
    <div class="card status"><span class="err">Download failed: {prog.message}</span><button class="btn" onclick={() => call('install_game', { id: pack.id })}>Retry</button></div>
  {:else if !ready}
    <div class="card status"><span class="muted">Game files are not downloaded yet.</span><button class="btn" onclick={() => call('install_game', { id: pack.id })}>Download</button></div>
  {/if}

  {#if updates.length}
    <div class="card status">
      <span>{updates.length} {updates.length === 1 ? 'update' : 'updates'} available: {updates.map((u) => u.title).join(', ')}</span>
      <button class="btn" disabled={busy} onclick={updateAll}>Update all</button>
    </div>
  {/if}

  {#if toReview.length}
    <div class="card status notice" role="status">
      <span><i class="ndot"></i>{toReview.length} {toReview.length === 1 ? 'mod wants' : 'mods want'} review. The game will still start.</span>
      <button class="link" onclick={() => openAudit({ chip: 'flagged' })}>Open audit</button>
    </div>
  {/if}

  {#if auditOpen}
    <Audit {pack} {report} icons={Object.fromEntries(records.map((r) => [r.file, r.icon]))} busy={auditBusy} focus={auditFocus} onrun={audit} onclose={() => (auditOpen = false)} onchanged={load} />
  {/if}

  {#if frameOpen}
    <FrameCost {pack} accountId={activeAccount()?.id ?? null} onclose={() => (frameOpen = false)} />
  {/if}

  <div class="tabs">
    {#each tabs as [k, label]}<button class:on={tab === k} onclick={() => (tab = k)}>{label}</button>{/each}
    <span class="acts">
    <button class="deps" title="Check what this pack's mods need" aria-label="Check needed mods" onclick={() => (depsOpen = true)}>
        <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="6" cy="6" r="2.5" /><circle cx="18" cy="6" r="2.5" /><circle cx="12" cy="18" r="2.5" /><path d="M8 7.5l3 8M16 7.5l-3 8" /></svg>
    </button>
      <button class="trash" title={running ? 'Close the game first' : 'Delete this instance'} aria-label="Delete instance" disabled={!!running} onclick={() => (deleting = true)}>
        <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3" /></svg>
    </button>
    </span>
  </div>

  {#if deleting}
    <Confirm title="Delete {pack.name}?" confirmLabel="Delete" danger busy={deleteBusy} oncancel={() => (deleting = false)} onconfirm={deleteIt}>
      <p>Are you sure you want to delete this instance? Everything in it goes: mods, worlds, screenshots, settings and backups. This cannot be undone.</p>
    </Confirm>
  {/if}

  {#if content.includes(tab)}
    {#if items.length === 0}
      <div class="drop">
        <div style="font-weight:500">{empty[tab]}</div>
        <div class="muted">Drag mods, resource packs, shaders or worlds onto this window. Berger puts each in the right folder.</div>
        {#if tab === 'mod' && pack.loader !== 'vanilla'}<div><button class="btn" disabled={busy || running} onclick={() => (fasterOpen = true)}>Add performance mods</button></div>{/if}
      </div>
    {:else}
      <div style="display:flex;flex-direction:column;gap:6px">
        {#each items as it (it.name)}
          {@const r = known[it.name.replace(/\.disabled$/, '')]}
          {@const up = r && updates.find((u) => u.project_id === r.project_id)}
          <div class="card item" class:off={!it.enabled}>
            {#if tab !== 'world'}
              {#if tab === 'mod' && trust[it.name]}
                <button class="ico" class:review={trust[it.name].trust === 'flagged'} title="{trustMeta[trust[it.name].trust].label}. {trustText(trust[it.name], true)}" aria-label="{trustMeta[trust[it.name].trust].label}: {it.name}. Open details" onclick={() => openAudit({ name: it.name })}><Icon src={r?.icon} name={r?.title ?? it.name} size={28} /></button>
              {:else}
                <span class="ico"><Icon src={r?.icon} name={r?.title ?? it.name} size={28} /></span>
              {/if}
            {/if}
            <div style="flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap">
              {#if r}<b>{r.title}</b> <span class="muted">{r.version_number}</span>{:else}{it.name.replace(/\.disabled$/, '')}{/if}
              {#if up}<span class="chip accent" style="margin-left:8px">{up.to} available</span>{/if}
            </div>
            <span class="muted" style="font-size:12px">{fmtSize(it.size)}</span>
            {#if r}<button class="btn" onclick={() => showVersions(r)}>Versions</button>{/if}
            {#if tab === 'world' && worldNames.has(it.name)}<button class="btn" disabled={!!playHint} title={playHint} aria-label="Play {it.name}" onclick={() => jump('world', it.name)}>Play</button>{/if}
            {#if tab === 'mod'}<Toggle on={it.enabled} label="Enable {it.name}" onchange={() => toggle(it)} />{/if}
            <button class="btn" class:bad={armed === it.name} onclick={() => del(it)}>{armed === it.name ? 'Sure?' : 'Delete'}</button>
          </div>
          {#if r && openVersions === r.project_id}
            <div class="card vers">
              {#each versions as v (v.id)}
                <div class="vrow">
                  <span class="mono">{v.version_number}</span><span class="chip">{v.version_type}</span>
                  <span style="flex:1"></span>
                  <button class="btn" onclick={() => changelog(v)}>Changelog</button>
                  <button class="btn" disabled={busy || v.id === r.version_id} onclick={() => applyVersion(v.id, r.title)}>{v.id === r.version_id ? 'Current' : 'Use this'}</button>
                </div>
              {:else}<div class="muted">Loading versions...</div>{/each}
              {#if log}<pre class="cl">{log}</pre>{/if}
            </div>
          {/if}
        {/each}
      </div>
      <div class="muted" style="font-size:12px">Drag more files onto the window to add them.{#if tab === 'mod' && pack.loader !== 'vanilla'}{' '}<button class="link" disabled={busy} onclick={() => (fasterOpen = true)}>Add performance mods</button>{/if}</div>
    {/if}
    {#if tab === 'world' && places?.unsupported}<div class="muted" style="font-size:12px" role="status">{places.unsupported}</div>{/if}
    {#if tab === 'world' && places}<Servers servers={places.servers} hint={playHint} onplay={(addr) => jump('server', addr)} />{/if}
  {:else if tab === 'backups'}
    <Backups {pack} onrestore={load} />
  {:else if tab === 'files'}
    <Files {pack} />
  {:else if tab === 'logs'}
    <Logs {pack} ontab={(k) => (tab = k)} />
  {:else if tab === 'health'}
    <Health {pack} onchange={load} />
  {:else if glob}
    <PackEdit {pack} onchange={() => onrefresh?.()} onduplicated={(c) => onopen?.(c)} />
    <div class="muted" style="font-size:13px">Anything you leave off uses your default from Settings.</div>
    {#if others.length}
      <div class="copyset">
        <label for="copy-from" class="muted" style="font-size:12px">Copy settings from another pack</label>
        <div style="display:flex;gap:8px;flex-wrap:wrap">
          <select id="copy-from" class="in" bind:value={copyFrom}>
            <option value="">Choose a pack</option>
            {#each others as o (o.id)}<option value={o.id}>{o.name}</option>{/each}
          </select>
          <button class="btn" disabled={!copyFrom} onclick={copySettings}>Copy settings</button>
        </div>
        <div class="muted" style="font-size:12px">Copies memory, Java and window choices. It does not change mods, worlds, or the version.</div>
      </div>
    {/if}
    <div class="card sec">
      <div class="field">
        <div><div class="name">Memory</div><div class="hint">{custom.memory() ? 'Custom for this pack' : 'Using default: ' + (glob.memory_mb / 1024).toFixed(1) + ' GB'}</div></div>
        <div class="ctl">
          {#if custom.memory()}<Memory value={ov.memory_mb} total={sys.total_memory_mb} recommended={rec} onchange={(v) => setOv({ memory_mb: v })} />{/if}
          <Toggle on={custom.memory()} label="Custom memory" onchange={(v) => setOv({ memory_mb: v ? (rec ?? glob.memory_mb) : null })} />
        </div>
      </div>
      <div class="field">
        <div><div class="name">Java flags</div><div class="hint">{custom.jvm() ? 'Custom for this pack' : 'Using default: ' + glob.jvm_preset}</div></div>
        <div class="ctl">
          {#if custom.jvm()}<Jvm preset={ov.jvm_preset} args={ov.jvm_args ?? ''} onchange={(v) => setOv({ jvm_preset: v.preset, jvm_args: v.args })} />{/if}
          <Toggle on={custom.jvm()} label="Custom Java flags" onchange={(v) => setOv(v ? { jvm_preset: glob.jvm_preset, jvm_args: glob.jvm_args } : { jvm_preset: null, jvm_args: null })} />
        </div>
      </div>
      <div class="field">
        <div><div class="name">Java installation</div><div class="hint">{custom.java() ? 'Custom for this pack' : 'Using default: ' + (glob.java_path ?? 'Automatic')}</div></div>
        <div class="ctl">
          {#if custom.java()}<JavaPick value={ov.java_path} onchange={(v) => setOv({ java_path: v ?? '' })} />{/if}
          <Toggle on={custom.java()} label="Custom Java" onchange={(v) => setOv({ java_path: v ? (glob.java_path ?? '') : null })} />
        </div>
      </div>
      <div class="field">
        <div><div class="name">Window</div><div class="hint">{custom.window() ? 'Custom for this pack' : 'Using default: ' + glob.width + ' x ' + glob.height}</div></div>
        <div class="ctl">
          {#if custom.window()}
            <input class="in num" type="number" value={ov.width} onchange={(e) => setOv({ width: Math.round(+e.currentTarget.value || 1280) })} aria-label="Width" /> x
            <input class="in num" type="number" value={ov.height} onchange={(e) => setOv({ height: Math.round(+e.currentTarget.value || 720) })} aria-label="Height" />
            <label class="muted" style="font-size:12px"><input type="checkbox" checked={ov.fullscreen} onchange={(e) => setOv({ fullscreen: e.currentTarget.checked })} /> Fullscreen</label>
          {/if}
          <Toggle on={custom.window()} label="Custom window" onchange={(v) => setOv(v ? { width: glob.width, height: glob.height, fullscreen: glob.fullscreen } : { width: null, height: null, fullscreen: null })} />
        </div>
      </div>
    </div>
  {/if}
</section>

{#if over && content.includes(tab) && !ui.coverDrop && !ui.frameDrop}
  <div class="overlay"><div><b>Drop to add to {pack.name}</b><div class="muted">Mods, resource packs, shaders and worlds go in the right folder.</div></div></div>
{/if}

<style>
  .copyset{display:flex;flex-direction:column;gap:6px;align-items:flex-start}
  .eatrow{flex-direction:row!important;align-items:center;gap:16px}
  .eatinfo{flex:1;display:flex;flex-direction:column;gap:8px}
  .status{padding:12px 16px;display:flex;flex-direction:column;gap:8px}
  .status:has(button){flex-direction:row;justify-content:space-between;align-items:center}
  .drop{border:1px dashed var(--line2);border-radius:6px;padding:36px;text-align:center;display:flex;flex-direction:column;gap:10px;align-items:center}
  .item{display:flex;align-items:center;gap:14px;padding:10px 14px}
  .item.off{opacity:.55}
  .ico{display:block;width:28px;height:28px;flex-shrink:0;padding:0;border:0;background:none;border-radius:6px}
  button.ico{cursor:pointer}
  .ico.review{box-shadow:0 0 0 2px var(--bad)}
  .notice:has(button){align-items:center}
  .ndot{display:inline-block;width:8px;height:8px;border-radius:50%;background:var(--bad);margin-right:10px}
  .btn.bad{border-color:var(--bad);color:var(--bad)}
  .tags{display:flex;gap:6px;flex-wrap:wrap;margin-top:10px;align-items:center}
  .x{background:none;border:0;padding:0 0 0 4px;color:var(--mute);font-size:13px}
  .tagin{width:70px;background:none;border:0;border-bottom:1px solid var(--line2);padding:1px 2px;font-size:12px;color:var(--text)}
  .vers{padding:10px 14px;margin:-2px 0 4px 18px;display:flex;flex-direction:column;gap:8px}
  .vrow{display:flex;align-items:center;gap:10px}
  .cl{margin:0;padding:10px;background:var(--bg-sidebar);border-radius:6px;font-size:12px;white-space:pre-wrap;max-height:160px;overflow:auto}
  .link{background:none;border:0;padding:0;color:var(--text-1);text-decoration:underline;font-size:12px}
  .overlay{position:fixed;inset:0;left:240px;background:color-mix(in srgb,var(--bg-base) 88%,transparent);border:2px dashed var(--accent);display:flex;align-items:center;justify-content:center;text-align:center;font-size:18px;z-index:40;pointer-events:none}
  .tabs .acts{margin-left:auto;display:flex;gap:14px;flex-shrink:0}
  .tabs .deps{padding:0 0 9px;color:var(--text-2)}
  .tabs .deps:hover{color:var(--text-1)}
  .tabs .trash{color:var(--bad);padding:0 0 9px}
  .tabs .trash:hover{color:var(--bad);opacity:.8}
  .tabs .trash:disabled{opacity:.35}
</style>
