<script>
  import { call } from './lib.js'
  import { say } from './store.svelte.js'
  import Toggle from './Toggle.svelte'
  import Icon from './Icon.svelte'

  // Turn a pack into server files: which mods go on a server, the settings, and a folder and zip ready for a host.
  let { packs } = $props()

  let catalog = $state(null)
  let packId = $state('')
  let cfg = $state(null)
  let plan = $state(null)
  let busy = $state(false)
  let building = $state(false)
  let built = $state(null)
  let showProps = $state(false)
  let timer

  call('server_catalog').then((c) => (catalog = c)).catch((e) => say(String(e), true))

  const host = $derived(catalog?.hosts.find((h) => h.id === cfg?.host))
  const counts = $derived({ on: plan?.items.filter((i) => i.include).length ?? 0, all: plan?.items.length ?? 0, unknown: plan?.items.filter((i) => i.side === 'unknown' && !i.include).length ?? 0 })
  const sideLabel = { server: 'Server', both: 'Both', client: 'Client only', unknown: 'Unknown', off: 'Off in pack' }

  $effect(() => { if (!packId && packs.length) pick(packs[0].id) })

  async function pick(id) {
    packId = id
    built = null
    plan = null
    try {
      cfg = await call('server_config', { id })
      await refresh()
    } catch (e) { say(String(e), true) }
  }
  async function refresh() {
    busy = true
    try { plan = await call('server_plan', { id: packId }) } catch (e) { say(String(e), true) }
    busy = false
  }
  function save() {
    clearTimeout(timer)
    timer = setTimeout(() => call('server_save', { id: packId, config: $state.snapshot(cfg) }).catch((e) => say(String(e), true)), 350)
  }
  function setItem(it, on) {
    it.include = on
    if (on === it.default_include) delete cfg.overrides[it.file]
    else cfg.overrides[it.file] = on
    save()
  }
  const val = (p) => cfg.properties[p.key] ?? p.default
  function setProp(p, v) {
    const s = String(v)
    if (s.trim() === p.default) delete cfg.properties[p.key]
    else cfg.properties[p.key] = s
    save()
  }
  async function pickSoftware(v) { cfg.software = v; save(); await refresh() }
  async function build() {
    building = true
    built = null
    try {
      await call('server_save', { id: packId, config: $state.snapshot(cfg) })
      built = await call('server_build', { id: packId })
    } catch (e) { say(String(e), true) }
    building = false
  }
</script>

<div class="card box">
  <div class="head">
    <div>
      <div class="t">Server builder</div>
      <div class="muted">Turn a pack into server files. Berger checks which mods run on a server, you adjust the list and the settings, and it writes a folder and a zip. Nothing is uploaded.</div>
    </div>
  </div>

  {#if !packs.length}
    <div class="muted">Make a pack first. The server is built from one.</div>
  {:else if catalog && cfg}
    <div class="grid">
      <label class="f"><span class="l">Pack</span>
        <select class="in" value={packId} onchange={(e) => pick(e.currentTarget.value)}>{#each packs as p}<option value={p.id}>{p.name}</option>{/each}</select>
      </label>
      <label class="f"><span class="l">Where will it run</span>
        <select class="in" bind:value={cfg.host} onchange={save}>{#each catalog.hosts as h}<option value={h.id}>{h.name}</option>{/each}</select>
      </label>
      <label class="f"><span class="l">Server software</span>
        <select class="in" value={cfg.software} onchange={(e) => pickSoftware(e.currentTarget.value)}>{#each catalog.software as s}<option value={s.id}>{s.name}</option>{/each}</select>
      </label>
      <label class="f"><span class="l">Memory (MB)</span>
        <input class="in" type="number" min="512" step="512" bind:value={cfg.memory_mb} oninput={save} disabled={!host?.runs_jar} />
      </label>
    </div>
    {#if host}<div class="muted note">{host.note}</div>{/if}
    {#if host?.runs_jar}
      <label class="eula"><input type="checkbox" bind:checked={cfg.accept_eula} onchange={save} /> I agree to the <a href="https://aka.ms/MinecraftEULA" target="_blank" rel="noreferrer">Minecraft EULA</a>. Berger only writes the agreement file when this is ticked.</label>
    {/if}

    <div class="sub">
      <div class="t2">Mods <span class="muted tnum">{counts.on} of {counts.all} go on the server</span></div>
      <button class="btn" disabled={busy} onclick={refresh}>{busy ? 'Checking' : 'Check again'}</button>
    </div>
    {#if plan?.notes.length}{#each plan.notes as n}<div class="warn">{n}</div>{/each}{/if}
    {#if counts.unknown}<div class="warn">{counts.unknown} file{counts.unknown === 1 ? ' is' : 's are'} not on Modrinth, so Berger left {counts.unknown === 1 ? 'it' : 'them'} out. Turn on any that belong on the server.</div>{/if}

    {#if busy && !plan}<div class="muted">Checking which mods run on a server...</div>
    {:else if plan && !plan.items.length}<div class="muted">This pack has no mods. The server will be plain Minecraft.</div>
    {:else if plan}
      <div class="list">
        {#each plan.items as it (it.file)}
          <div class="row" class:off={!it.include}>
            <Icon src={it.icon} name={it.title} size={24} />
            <div class="nm"><b>{it.title}</b> <span class="muted">{it.why}</span></div>
            <span class="chip">{sideLabel[it.side]}</span>
            <Toggle on={it.include} label="Put {it.title} on the server" onchange={(v) => setItem(it, v)} />
          </div>
        {/each}
      </div>
    {/if}

    <div class="sub">
      <div class="t2">Server settings <span class="muted">Only changed ones are written</span></div>
      <button class="btn" onclick={() => (showProps = !showProps)}>{showProps ? 'Hide' : 'Show'}</button>
    </div>
    {#if showProps}
      <div class="props">
        {#each catalog.props as p (p.key)}
          <div class="field">
            <div><div class="name">{p.label} <span class="muted mono k">{p.key}</span></div><div class="hint">{p.hint}</div></div>
            <div class="ctl">
              {#if p.kind === 'bool'}
                <Toggle on={val(p) === 'true'} label={p.label} onchange={(v) => setProp(p, v ? 'true' : 'false')} />
              {:else if p.kind === 'choice'}
                <select class="in" value={val(p)} onchange={(e) => setProp(p, e.currentTarget.value)}>{#each p.choices as c}<option value={c}>{c}</option>{/each}</select>
              {:else}
                <input class="in" type={p.kind === 'number' ? 'number' : 'text'} value={val(p)} oninput={(e) => setProp(p, e.currentTarget.value)} />
              {/if}
            </div>
          </div>
        {/each}
      </div>
    {/if}

    <div class="foot">
      <button class="btn primary" disabled={building || busy} onclick={build}>{building ? 'Building...' : 'Build server files'}</button>
      <span class="muted">Needs Java {plan?.java ?? ''} or newer on the machine that runs it.</span>
    </div>
    {#if built}
      <div class="card done">
        <div style="font-weight:500">Done. {built.mods} mod{built.mods === 1 ? '' : 's'}{built.jar ? ', plus the server program and start scripts' : ''}.</div>
        <div class="muted mono path">{built.zip}</div>
        {#each built.notes as n}<div class="warn">{n}</div>{/each}
        <div class="row2"><button class="btn" onclick={() => call('server_open', { id: packId })}>Open folder</button></div>
      </div>
    {/if}
  {:else}
    <div class="muted">Loading...</div>
  {/if}
</div>

<style>
  .box{padding:16px 20px;display:flex;flex-direction:column;gap:12px}
  .t{font-size:15px;font-weight:500}
  .t2{font-weight:500;display:flex;gap:10px;align-items:baseline}
  .grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(210px,1fr));gap:12px}
  .f{display:flex;flex-direction:column;gap:4px}
  .l{font-size:12px;color:var(--text-2)}
  .note{font-size:12px}
  .eula{font-size:13px;display:flex;gap:8px;align-items:flex-start}
  .eula a{color:inherit;text-decoration:underline}
  .sub{display:flex;justify-content:space-between;align-items:center;gap:12px;margin-top:4px}
  .warn{font-size:12px;color:var(--text-2)}
  .list{display:flex;flex-direction:column;border:1px solid var(--line);border-radius:var(--r-panel);max-height:360px;overflow-y:auto}
  .row{display:flex;align-items:center;gap:10px;padding:6px 12px;border-bottom:1px solid var(--line-faint)}
  .row:last-child{border-bottom:0}
  .row.off .nm{opacity:.6}
  .nm{flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
  .nm .muted{font-size:12px;margin-left:6px}
  .props{border:1px solid var(--line);border-radius:var(--r-panel);padding:0 16px}
  .k{font-size:11px;margin-left:6px}
  .foot{display:flex;align-items:center;gap:12px;margin-top:4px;flex-wrap:wrap}
  .done{padding:12px 14px;display:flex;flex-direction:column;gap:6px}
  .path{font-size:12px;word-break:break-all}
  .row2{display:flex;gap:8px}
</style>
