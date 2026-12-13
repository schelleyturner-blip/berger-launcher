<script>
  import { call, listen, fmtBytes } from './lib.js'
  import { say } from './store.svelte.js'
  import Confirm from './Confirm.svelte'
  // Shows where Berger keeps its data and lets the person move it. Everything is copied and checked first, and the old
  // folder stays until they delete it.
  let { current } = $props()

  let open = $state(false)
  let dest = $state('')
  let check = $state(null) // the answer to "can I move there"
  let checking = $state(false)
  let confirming = $state(false)
  let phase = $state('idle') // idle | running | done
  let progress = $state(null)
  let stopping = $state(false)
  let moved = $state(null)
  let failure = $state('')
  let old = $state(null) // [path, bytes] left behind by an earlier move
  let deleting = $state(null) // true while the delete dialog is open
  let busyDelete = $state(false)
  let drives = $state([])
  call('storage_drives').then((d) => (drives = d ?? [])).catch(() => {})
  function pickDrive(d) { dest = d.suggested; look() }
  let seq = 0

  const pct = $derived(progress?.total ? Math.min(100, Math.round((progress.done / progress.total) * 100)) : 0)

  async function loadOld() { old = (await call('data_old_folder').catch(() => null)) ?? null }
  loadOld()

  async function look() {
    const mine = ++seq
    failure = ''
    if (!dest.trim()) { check = null; return }
    checking = true
    try {
      const r = await call('data_move_preview', { dest: dest.trim() })
      if (mine === seq) check = r
    } catch (e) { if (mine === seq) failure = String(e) }
    if (mine === seq) checking = false
  }
  function typed() { check = null; clearTimeout(typed.t); typed.t = setTimeout(look, 400) }
  function useSuggested() { dest = check.suggested; look() }

  async function start() {
    confirming = false
    phase = 'running'
    stopping = false
    failure = ''
    progress = { stage: 'copy', done: 0, total: check?.bytes ?? 0, message: '' }
    const off = await listen('data-move', (p) => (progress = p))
    try {
      moved = await call('data_move_run', { dest: dest.trim() })
      phase = 'done'
    } catch (e) {
      phase = 'idle'
      failure = String(e) === 'Cancelled.' ? 'Cancelled. Nothing was changed and the new folder was removed.' : String(e)
    }
    off?.()
  }
  async function stop() { stopping = true; await call('data_move_cancel').catch(() => {}) }
  const restart = () => call('restart_app')

  async function removeOld() {
    busyDelete = true
    try {
      const freed = await call('data_delete_old')
      say(`Deleted the old folder and freed ${fmtBytes(freed)}.`)
      deleting = null
      old = null
    } catch (e) { say(String(e), true); deleting = null }
    busyDelete = false
  }
</script>

<div class="field">
  <div><div class="name">Data folder</div><div class="hint mono">{current}</div></div>
  <div class="ctl">
    <button class="btn" onclick={() => call('open_folder', {})}>Open folder</button>
    <button class="btn" aria-expanded={open} aria-controls="df-panel" onclick={() => (open = !open)}>Move…</button>
  </div>
</div>

{#if old && phase !== 'done'}
  <div class="note" role="status">
    <div>Berger left your old data folder where it was, so nothing could be lost. It holds <span class="tnum">{fmtBytes(old[1])}</span>.</div>
    <div class="mono muted small">{old[0]}</div>
    <div><button class="btn" onclick={() => (deleting = true)}>Delete old folder</button></div>
  </div>
{/if}

{#if open}
  <div class="panel" id="df-panel">
    {#if phase === 'done'}
      <div role="status">
        <div class="lead">Everything is copied and checked.</div>
        <div class="muted small tnum">{moved.files.toLocaleString('en-US')} files, {fmtBytes(moved.bytes)}, now in {moved.to}</div>
        <p class="small">Restart Berger to start using the new folder. Please do not change packs until it restarts, because those changes would stay in the old folder.</p>
        <button class="btn primary" onclick={restart}>Restart now</button>
      </div>
    {:else if phase === 'running'}
      <div role="status" aria-live="polite">
        <div class="lead">{progress.stage === 'check' ? 'Checking every file' : progress.stage === 'finish' ? 'Switching over' : 'Copying'}</div>
        <div class="bar" role="progressbar" aria-valuenow={pct} aria-valuemin="0" aria-valuemax="100" aria-label="Move progress"><i style="width:{pct}%"></i></div>
        <div class="muted small tnum">{fmtBytes(progress.done)} of {fmtBytes(progress.total)} · {progress.message}</div>
      </div>
      <button class="btn" disabled={stopping} onclick={stop}>{stopping ? 'Stopping…' : 'Cancel'}</button>
    {:else}
      <div class="risk" role="note"><b>Moving is very risky.</b> It can corrupt your instances if the move is interrupted or the drive fails. Berger copies and checks everything and never touches the old folder, but back up anything you cannot lose first. Close the game before you start.</div>
      {#if drives.length}
        <div class="fld">
          <span class="lbl">Drives</span>
          <div class="chips">
            {#each drives as d (d.mount)}<button class="chip" class:on={dest === d.suggested} onclick={() => pickDrive(d)}>{d.mount} <span class="tnum">{fmtBytes(d.free)} free</span>{d.removable ? ' (removable)' : ''}</button>{/each}
          </div>
        </div>
      {/if}
      <div class="fld">
        <label for="df-dest">New folder</label>
        <input id="df-dest" class="in mono" placeholder="D:\Games\Berger Launcher" bind:value={dest} oninput={typed} onkeydown={(e) => e.key === 'Enter' && look()} />
        <div class="muted small">A new or empty folder, on a drive with room. Berger copies everything there, checks each file, then asks you to restart.</div>
      </div>
      {#if checking}<div class="muted small" role="status">Checking…</div>{/if}
      {#if failure}<div class="err small" role="alert">{failure}</div>{/if}
      {#if check}
        <div class="small tnum">{check.files.toLocaleString('en-US')} files, {fmtBytes(check.bytes)}{#if check.free != null} · {fmtBytes(check.free)} free there{/if}</div>
        {#each check.problems as p}<div class="err small" role="alert">{p}</div>{/each}
        {#if check.suggested}<div><button class="btn" onclick={useSuggested}>Use {check.suggested}</button></div>{/if}
        <div><button class="btn primary" disabled={!check.ok} onclick={() => (confirming = true)}>Move to this folder</button></div>
      {/if}
    {/if}
  </div>
{/if}

{#if confirming}
  <Confirm title="Move Berger's data?" confirmLabel="Start the move" oncancel={() => (confirming = false)} onconfirm={start}>
    <p style="margin:0">Berger copies <b class="tnum">{check.files.toLocaleString('en-US')} files ({fmtBytes(check.bytes)})</b> to <span class="mono">{check.to}</span> and checks each one against the original.</p>
    <ul class="plain">
      <li>The old folder is not changed or deleted.</li>
      <li>If anything does not match, or you cancel, the new folder is removed and nothing changes.</li>
      <li>When it is done, Berger asks you to restart.</li>
      <li>It is still risky. If the drive is unplugged or fails later, your instances on it can be lost or corrupted.</li>
    </ul>
  </Confirm>
{/if}

{#if deleting}
  <Confirm title="Delete the old folder?" confirmLabel="Delete {old ? fmtBytes(old[1]) : ''}" danger busy={busyDelete} oncancel={() => (deleting = null)} onconfirm={removeOld}>
    <p style="margin:0">This deletes <span class="mono">{old?.[0]}</span> and everything in it. Berger already runs from the new folder, and every file there was checked when it was copied.</p>
    <p style="margin:0">This cannot be undone.</p>
  </Confirm>
{/if}

<style>
  .panel{display:flex;flex-direction:column;gap:10px;padding:12px 0 16px;border-bottom:1px solid var(--line-faint)}
  .fld{display:flex;flex-direction:column;align-items:flex-start;gap:4px}
  .fld label{font-size:12px;color:var(--text-2)}
  .fld input{width:100%;max-width:460px}
  .small{font-size:12px}
  .risk{padding:10px 12px;border:1px solid var(--bad);border-radius:var(--r-ctl);font-size:12px;color:var(--text-2)}
  .risk b{color:var(--bad)}
  .lbl{font-size:12px;color:var(--text-2)}
  .chips{display:flex;gap:6px;flex-wrap:wrap}
  .err{color:var(--bad)}
  .lead{font-weight:500;margin-bottom:6px}
  .note{display:flex;flex-direction:column;gap:6px;padding:12px 0;border-bottom:1px solid var(--line-faint);font-size:13px}
</style>
