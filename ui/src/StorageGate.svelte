<script>
  import { call, fmtBytes } from './lib.js'
  import { say } from './store.svelte.js'
  import Confirm from './Confirm.svelte'
  // Two things can stop the app at the door. On the very first run: where should Berger keep its files? And later:
  // the drive Berger's files are on is not there. Both are answered before anything else shows.
  let { status, onclose } = $props()

  let drives = $state([])
  let pick = $state('default') // 'default', a drive's folder, or 'custom'
  let custom = $state('')
  let busy = $state(false)
  let error = $state('')
  let fresh = $state(false)
  let again = $state('')

  call('storage_drives').then((d) => (drives = d ?? [])).catch(() => {})

  const chosen = $derived(pick === 'custom' ? custom.trim() : pick === 'default' ? '' : pick)
  const restart = () => call('restart_app')

  async function go() {
    busy = true
    error = ''
    try {
      await call('storage_choose', { dest: chosen || null })
      if (chosen) await restart()
      else onclose()
    } catch (e) { error = String(e) }
    busy = false
  }

  async function retry() {
    again = ''
    const s = await call('storage_status').catch(() => null)
    if (s && !s.missing) await restart()
    else again = 'Still not there. Plug the drive in, wait a few seconds, then try again.'
  }
  async function startOver() {
    busy = true
    try { await call('storage_forget'); await restart() } catch (e) { say(String(e), true); fresh = false }
    busy = false
  }
</script>

<div class="gate" role="dialog" aria-modal="true" aria-labelledby="sg-t">
  {#if status.missing}
    <div class="box">
      <h1 id="sg-t">Your Berger drive is not connected</h1>
      <p>Berger keeps your packs, worlds and game files here, and that place cannot be found right now:</p>
      <p class="mono path">{status.missing}</p>
      <p>Nothing was deleted. Plug the drive back in, then try again.</p>
      {#if again}<div class="muted" role="status">{again}</div>{/if}
      <div class="row">
        <button class="btn primary" data-first onclick={retry}>Try again</button>
        <button class="btn" onclick={() => (fresh = true)}>Start fresh on this computer</button>
      </div>
    </div>
    {#if fresh}
      <Confirm title="Start fresh on this computer?" confirmLabel="Start fresh" busy={busy} oncancel={() => (fresh = false)} onconfirm={startOver}>
        <p style="margin:0">Berger will use an empty folder on this computer. Your packs and worlds stay on the other drive, untouched. You can move Berger back to that drive later from Settings.</p>
      </Confirm>
    {/if}
  {:else}
    <div class="box">
      <h1 id="sg-t">Where should Berger keep your games?</h1>
      <p>Games, mods and worlds take a lot of room. Pick the drive with the most free space.</p>
      <div class="opts" role="radiogroup" aria-label="Where to keep Berger's files">
        <button role="radio" aria-checked={pick === 'default'} class:on={pick === 'default'} onclick={() => (pick = 'default')}>
          <b>This computer's main drive</b><span class="mono sub">{status.default_dir}</span><span class="sub">Recommended unless that drive is short on space</span>
        </button>
        {#each drives as d (d.mount)}
          <button role="radio" aria-checked={pick === d.suggested} class:on={pick === d.suggested} onclick={() => (pick = d.suggested)}>
            <b>{d.name ? d.name + ' ' : ''}({d.mount})</b>
            <span class="sub tnum">{fmtBytes(d.free)} free of {fmtBytes(d.total)}</span>
            <span class="mono sub">{d.suggested}</span>
            {#if d.removable}<span class="warn">Removable drive. If you unplug it, Berger cannot open your games until it is back.</span>{/if}
          </button>
        {/each}
        <button role="radio" aria-checked={pick === 'custom'} class:on={pick === 'custom'} onclick={() => (pick = 'custom')}>
          <b>Another folder</b>
          {#if pick === 'custom'}<input class="in mono" placeholder="D:\Games\Berger Launcher" aria-label="Folder path" bind:value={custom} onclick={(e) => e.stopPropagation()} />{/if}
        </button>
      </div>
      {#if error}<div class="err" role="alert">{error}</div>{/if}
      <div class="row">
        <button class="btn primary lg" disabled={busy || (pick === 'custom' && !custom.trim())} onclick={go}>{chosen ? 'Use this drive' : 'Continue'}</button>
      </div>
      <p class="muted small">You can change this later in Settings, but moving a lot of data is risky and can corrupt an instance. Choosing now, before you have any packs, is the safe time.</p>
    </div>
  {/if}
</div>

<style>
  .gate{position:fixed;inset:0;z-index:200;background:var(--bg-base);display:flex;align-items:center;justify-content:center;padding:24px;overflow:auto}
  .box{width:100%;max-width:560px;display:flex;flex-direction:column;gap:12px}
  h1{margin:0;font-size:24px}
  p{margin:0;color:var(--text-2)}
  .path{color:var(--text-1);word-break:break-all}
  .opts{display:flex;flex-direction:column;gap:8px}
  .opts button{display:flex;flex-direction:column;align-items:flex-start;gap:3px;text-align:left;padding:12px 14px;background:var(--bg-raised);border:1px solid var(--line);border-radius:var(--r-panel);color:var(--text-1)}
  .opts button:hover{border-color:var(--line-strong)}
  .opts button.on{border-color:var(--accent);box-shadow:0 0 0 1px var(--accent)}
  .sub{font-size:12px;color:var(--text-3)}
  .warn{font-size:12px;color:var(--warn)}
  .opts input{width:100%;margin-top:4px}
  .row{display:flex;gap:10px;flex-wrap:wrap;margin-top:4px}
  .small{font-size:12px}
  .err{color:var(--bad);font-size:13px}
</style>
