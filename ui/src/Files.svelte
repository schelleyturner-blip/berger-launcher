<script>
  import { call, fmtDate, fmtSize } from './lib.js'
  import { games, say } from './store.svelte.js'
  import Confirm from './Confirm.svelte'
  // Browse the pack's folder and edit its text files. Berger saves a copy of the old file before each save.
  let { pack } = $props()

  let path = $state('') // folder shown, relative to the pack
  let entries = $state([])
  let loading = $state(true)
  let problem = $state('')
  let file = $state(null) // the open file
  let text = $state('')
  let versions = $state([])
  let saving = $state(false)
  let leaving = $state(null) // function to run if the person discards their changes
  let showVersions = $state(false)

  const dirty = $derived(!!file && text !== file.text)
  const running = $derived(!!games.running[pack.id])
  const crumbs = $derived(path ? path.split('/') : [])
  const locked = $derived(file?.read_only || (running ? 'Close the game first. It would write its own copy of this file when it closes.' : ''))

  async function open_dir(p) {
    loading = true
    problem = ''
    try { entries = (await call('files_list', { id: pack.id, path: p })) ?? []; path = p } catch (e) { problem = String(e) }
    loading = false
  }
  open_dir('')

  const guard = (go) => (dirty ? (leaving = go) : go())
  const goTo = (p) => guard(() => { file = null; open_dir(p) })
  const join = (n) => (path ? path + '/' + n : n)

  async function openFile(e) {
    const p = join(e.name)
    try {
      file = await call('files_read', { id: pack.id, path: p })
      text = file.text
      showVersions = false
      versions = (await call('files_versions', { id: pack.id, path: p }).catch(() => [])) ?? []
    } catch (err) { say(String(err), true) }
  }
  const click = (e) => (e.dir ? goTo(join(e.name)) : e.text ? guard(() => openFile(e)) : null)

  async function save() {
    saving = true
    try {
      await call('files_write', { id: pack.id, path: file.path, text, expected_ms: file.modified_ms })
      say('Saved. The old version is kept under Earlier versions.')
      const keep = file.path
      file = await call('files_read', { id: pack.id, path: keep })
      text = file.text
      versions = (await call('files_versions', { id: pack.id, path: keep }).catch(() => [])) ?? []
      open_dir(path)
    } catch (err) { say(String(err), true) }
    saving = false
  }
  async function bring(v) {
    try { text = await call('files_read_version', { id: pack.id, name: v[0] }); showVersions = false; say('Loaded that version. Save to keep it.') } catch (err) { say(String(err), true) }
  }
  function onkey(e) { if ((e.ctrlKey || e.metaKey) && e.key === 's') { e.preventDefault(); if (dirty && !locked && !saving) save() } }
</script>

<div class="top">
  <nav class="crumbs" aria-label="Folder">
    <button class="link" onclick={() => goTo('')}>{pack.name}</button>
    {#each crumbs as c, i}<span class="muted" aria-hidden="true">/</span><button class="link" onclick={() => goTo(crumbs.slice(0, i + 1).join('/'))}>{c}</button>{/each}
  </nav>
  <button class="btn" onclick={() => open_dir(path)}>Refresh</button>
</div>

{#if problem}<div class="card err" role="alert">{problem}</div>{/if}

{#if loading}
  <div class="muted" role="status">Loading…</div>
{:else if entries.length === 0 && !problem}
  <div class="card empty">This folder is empty.</div>
{:else}
  <div class="list">
    {#each entries as e (e.name)}
      <button class="card row" class:on={file && file.path === join(e.name)} disabled={!e.dir && !e.text} onclick={() => click(e)} aria-label="{e.dir ? 'Open folder' : e.text ? 'Edit' : 'Cannot edit'} {e.name}">
        <span class="chip">{e.dir ? 'Folder' : e.text ? 'Text' : 'File'}</span>
        <span class="mono nm">{e.name}</span>
        <span class="muted small tnum">{e.dir ? '' : fmtSize(e.size)}{#if e.modified} · {fmtDate(e.modified)}{/if}</span>
      </button>
    {/each}
  </div>
{/if}

{#if file}
  <div class="editor">
    <div class="top">
      <div class="label mono" style="margin:0">{file.path}</div>
      <div class="actions">
        {#if versions.length}<button class="btn" aria-expanded={showVersions} onclick={() => (showVersions = !showVersions)}>Earlier versions ({versions.length})</button>{/if}
        <button class="btn" disabled={!dirty} onclick={() => (text = file.text)}>Undo changes</button>
        <button class="btn primary" disabled={!dirty || !!locked || saving} onclick={save}>{saving ? 'Saving…' : 'Save'}</button>
      </div>
    </div>
    {#if locked}<div class="muted small" role="status">{locked}</div>{/if}
    {#if showVersions}
      <div class="card vers">
        {#each versions as v}
          <div class="vrow"><span class="small tnum">{fmtDate(v[1])}</span><button class="btn" onclick={() => bring(v)}>Load this version</button></div>
        {/each}
      </div>
    {/if}
    <textarea class="ed mono" aria-label="Contents of {file.path}" spellcheck="false" readonly={!!locked} bind:value={text} onkeydown={onkey}></textarea>
    <div class="muted small">{dirty ? 'You have unsaved changes.' : 'No changes.'} Each save keeps a copy of the old file first.</div>
  </div>
{/if}

{#if leaving}
  <Confirm title="Leave without saving?" confirmLabel="Discard changes" danger oncancel={() => (leaving = null)} onconfirm={() => { const g = leaving; leaving = null; g() }}>
    <p style="margin:0">Your changes to <span class="mono">{file?.path}</span> have not been saved.</p>
  </Confirm>
{/if}

<style>
  .top{display:flex;justify-content:space-between;align-items:center;gap:12px;flex-wrap:wrap}
  .crumbs{display:flex;gap:6px;align-items:center;flex-wrap:wrap;font-size:13px}
  .link{background:none;border:0;padding:2px 0;color:var(--text);text-decoration:underline;font-size:13px;cursor:pointer}
  .list{display:flex;flex-direction:column;gap:4px;max-height:300px;overflow:auto}
  .row{display:flex;align-items:center;gap:12px;padding:7px 14px;background:var(--card);color:var(--text);text-align:left}
  .row:disabled{opacity:.55;cursor:default}
  .row.on{border-color:var(--accent)}
  .nm{flex:1;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
  .small{font-size:12px}
  .empty{padding:24px;text-align:center;color:var(--mute)}
  .err{padding:12px 14px;color:var(--bad)}
  .editor{display:flex;flex-direction:column;gap:8px}
  .actions{display:flex;gap:8px;flex-wrap:wrap}
  .ed{width:100%;min-height:300px;padding:12px;background:var(--bg-sidebar);color:var(--text);border:1px solid var(--line);border-radius:6px;font:12px/1.5 'JetBrains Mono',ui-monospace,monospace;resize:vertical;box-sizing:border-box;white-space:pre;overflow:auto}
  .vers{padding:8px 14px;display:flex;flex-direction:column;gap:6px;max-height:180px;overflow:auto}
  .vrow{display:flex;justify-content:space-between;align-items:center}
</style>
