<script>
  import { call, onDrop, loaderLabel, kinds, fmtSize } from './lib.js'
  import { installs, say } from './store.svelte.js'
  import Toggle from './Toggle.svelte'
  import Memory from './Memory.svelte'
  import Jvm from './Jvm.svelte'
  import JavaPick from './JavaPick.svelte'

  let { pack, onbrowse } = $props()

  let tab = $state('mod')
  let items = $state([])
  let over = $state(false)
  let armed = $state('')
  let glob = $state(null)
  let sys = $state({ total_memory_mb: 16384 })
  let rec = $state(null)
  // svelte-ignore state_referenced_locally
  let ov = $state({ ...pack.overrides })

  const prog = $derived(installs[pack.id])
  const pct = $derived(prog && prog.total ? Math.round((prog.done / prog.total) * 100) : 0)
  const empty = { mod: 'No mods yet.', resourcepack: 'No resource packs yet.', shaderpack: 'No shader packs yet.', world: 'No worlds yet.' }

  async function load() {
    if (tab === 'settings') return
    try { items = await call('list_content', { id: pack.id, kind: tab }) } catch (e) { say(String(e), true) }
  }
  $effect(() => { tab; load() })

  async function init() {
    glob = await call('get_settings')
    sys = await call('system_info')
    rec = await call('recommended_memory', { id: pack.id })
  }
  init()

  // Files dragged onto the window go into this pack, sorted by what they are.
  $effect(() => {
    let off
    onDrop(async (e) => {
      if (e.type === 'enter' || e.type === 'over') over = true
      else if (e.type === 'leave') over = false
      else if (e.type === 'drop') {
        over = false
        if (!e.paths?.length) return
        try {
          const res = await call('add_files', { id: pack.id, paths: e.paths })
          const ok = res.filter((r) => r.ok)
          const bad = res.filter((r) => !r.ok)
          if (ok.length) { tab = ok[0].kind; await load() }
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

  // Per-pack overrides. A group is "custom" when its values are set.
  async function setOv(patch) {
    ov = { ...ov, ...patch }
    try { await call('save_overrides', { id: pack.id, overrides: $state.snapshot(ov) }) } catch (e) { say(String(e), true) }
  }
  const custom = {
    memory: () => ov.memory_mb != null,
    jvm: () => ov.jvm_preset != null,
    java: () => ov.java_path != null,
    window: () => ov.width != null
  }
</script>

<section class="page">
  <div style="display:flex;justify-content:space-between;align-items:flex-start;gap:16px">
    <div>
      <h1>{pack.name}</h1>
      <div class="mono muted" style="margin-top:6px;font-size:12px">{loaderLabel[pack.loader] ?? pack.loader} {pack.mc_version}</div>
    </div>
    <div style="display:flex;gap:8px">
      <button class="btn" onclick={() => onbrowse(pack)}>+ Add from Browse</button>
      <button class="btn" onclick={() => call('open_folder', { id: pack.id })}>Open folder</button>
      <button class="btn solid" disabled title="Launching arrives once Microsoft login is approved">Play</button>
    </div>
  </div>

  {#if prog?.state === 'running'}
    <div class="card status">
      <div style="display:flex;justify-content:space-between"><span>Downloading game files: {prog.stage}</span><span class="muted">{prog.done} of {prog.total}</span></div>
      <div class="bar"><i style="width:{pct}%"></i></div>
    </div>
  {:else if prog?.state === 'error'}
    <div class="card status"><span class="err">Download failed: {prog.message}</span><button class="btn" onclick={() => call('install_game', { id: pack.id })}>Retry</button></div>
  {:else if !pack.ready && prog?.state !== 'done'}
    <div class="card status"><span class="muted">Game files are not downloaded yet.</span><button class="btn accent" onclick={() => call('install_game', { id: pack.id })}>Download</button></div>
  {/if}

  <div class="tabs">
    {#each kinds as [k, label]}<button class:on={tab === k} onclick={() => (tab = k)}>{label}</button>{/each}
    <button class:on={tab === 'settings'} onclick={() => (tab = 'settings')}>Settings</button>
  </div>

  {#if tab !== 'settings'}
    {#if items.length === 0}
      <div class="drop">
        <div style="font-weight:600">{empty[tab]}</div>
        <div class="muted">Drag mods, resource packs, shaders or worlds onto this window. Berger puts each in the right folder.</div>
      </div>
    {:else}
      <div style="display:flex;flex-direction:column;gap:6px">
        {#each items as it (it.name)}
          <div class="card item" class:off={!it.enabled}>
            <div style="flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap">{it.name.replace(/\.disabled$/, '')}</div>
            <span class="muted" style="font-size:12px">{fmtSize(it.size)}</span>
            {#if tab === 'mod'}<Toggle on={it.enabled} label="Enable {it.name}" onchange={() => toggle(it)} />{/if}
            <button class="btn" class:bad={armed === it.name} onclick={() => del(it)}>{armed === it.name ? 'Sure?' : 'Delete'}</button>
          </div>
        {/each}
      </div>
      <div class="muted" style="font-size:12px">Drag more files onto the window to add them.</div>
    {/if}
  {:else if glob}
    <div class="muted" style="font-size:13px">Anything you leave off uses your default from Settings.</div>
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

{#if over}
  <div class="overlay"><div><b>Drop to add to {pack.name}</b><div class="muted">Mods, resource packs, shaders and worlds go in the right folder.</div></div></div>
{/if}

<style>
  .status{padding:12px 16px;display:flex;flex-direction:column;gap:8px}
  .status:has(button){flex-direction:row;justify-content:space-between;align-items:center}
  .drop{border:1px dashed var(--line2);border-radius:6px;padding:36px;text-align:center;display:flex;flex-direction:column;gap:6px}
  .item{display:flex;align-items:center;gap:14px;padding:10px 14px}
  .item.off{opacity:.55}
  .btn.bad{border-color:#f87171;color:#f87171}
  .overlay{position:fixed;inset:0;left:232px;background:rgba(12,12,13,.86);border:2px dashed var(--accent);display:flex;align-items:center;justify-content:center;text-align:center;font-size:18px;z-index:40;pointer-events:none}
</style>
